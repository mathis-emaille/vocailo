#[macro_use]
pub mod l10n;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod audio;
pub mod autostart;
pub mod claude;
pub mod dictation;
pub mod finalize;
pub mod icons;
pub mod recorder;
pub mod session;
pub mod settings;
pub mod telemetry;
pub mod transcribe;

use audio::{AudioApp, InputDevice, SourceSpec};
use recorder::{ActiveRecording, RecordStatus, StartResult};
use serde_json::json;
use session::{SessionMeta, Status};
use settings::Settings;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use transcribe::{native, Engine, Transcript};

pub struct AppState {
    settings_path: PathBuf,
    default_rec_dir: PathBuf,
    settings: Mutex<Settings>,
    recording: Mutex<Option<ActiveRecording>>,
    /// Sessions en cours de finalisation ou de transcription.
    busy: Mutex<HashSet<String>>,
    /// Modèle local en cours de téléchargement.
    downloading: Mutex<Option<String>>,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
    fn root(&self) -> PathBuf {
        self.settings().recordings_path(&self.default_rec_dir)
    }
}

type R<T> = Result<T, String>;

/// Exécute une fonction bloquante (COM/WASAPI, disque) hors du thread principal.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

// Toutes les commandes s'exécutent hors du thread de l'interface (`async`) : une lecture disque
// lente ne doit jamais figer la fenêtre.

// ------------------------------------------------------------------ réglages

/// Icône d'une application (data URL PNG), `None` si indisponible.
#[tauri::command(async)]
fn app_icon(exe: String) -> Option<String> {
    icons::get(&exe)
}

/// Forme d'onde d'un fichier audio : `bins` pics normalisés (0..1), mis en cache dans le dossier
/// interne de la session (`.vocailo/`), ou à côté du fichier hors session.
#[tauri::command(async)]
fn waveform(path: String, bins: usize) -> R<Vec<f32>> {
    let path = std::path::PathBuf::from(path);
    let bins = bins.clamp(16, 4000);
    let name = path.with_extension(format!("peaks{bins}.json"));
    let name = name.file_name().unwrap_or_default();
    let parent = path.parent().unwrap_or(std::path::Path::new("."));
    let sys = parent.join(session::SYS_DIR);
    let cache = if sys.is_dir() { sys.join(name) } else { parent.join(name) };
    if let Ok(raw) = std::fs::read(&cache) {
        if let Ok(v) = serde_json::from_slice::<Vec<f32>>(&raw) {
            return Ok(v);
        }
    }
    let pcm = transcribe::chunks::decode_mono_16k(&path)?;
    let per = (pcm.len() / bins).max(1);
    let mut peaks: Vec<f32> = pcm
        .chunks(per)
        .take(bins)
        .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    let max = peaks.iter().cloned().fold(1e-6, f32::max);
    peaks.iter_mut().for_each(|p| *p = (*p / max).sqrt());
    let _ = std::fs::write(&cache, serde_json::to_vec(&peaks).unwrap_or_default());
    Ok(peaks)
}

#[tauri::command(async)]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, state: State<AppState>, mut settings: Settings) -> R<()> {
    // L'identifiant d'installation ne vient jamais de l'interface.
    let previous = state.settings();
    settings.install_id = previous.install_id.clone();
    // Claude Desktop's config: an error only matters when the user just changed this setting.
    if let Err(e) = sync_desktop_access(settings.claude_desktop_access) {
        if settings.claude_desktop_access != previous.claude_desktop_access {
            return Err(e);
        }
    }
    settings.save(&state.settings_path)?;
    l10n::set(l10n::Lang::parse(&settings.language));
    autostart::sync(settings.autostart);
    *state.settings.lock().unwrap() = settings;
    dictation::purge(&app);
    dictation::register_shortcuts(&app);
    Ok(())
}

#[tauri::command(async)]
fn recordings_dir(state: State<AppState>) -> String {
    state.root().to_string_lossy().into_owned()
}

// ------------------------------------------------------------------ sources

#[tauri::command]
async fn list_audio_apps() -> R<Vec<AudioApp>> {
    blocking(audio::list_apps).await
}

#[tauri::command]
async fn list_input_devices() -> R<Vec<InputDevice>> {
    blocking(audio::list_input_devices).await
}

// ------------------------------------------------------------------ enregistrement

#[tauri::command]
async fn start_recording(
    app: AppHandle,
    sources: Vec<SourceSpec>,
    title: String,
) -> R<StartResult> {
    let app2 = app.clone();
    blocking(move || {
        let state = app2.state::<AppState>();
        let mut rec = state.recording.lock().unwrap();
        if rec.is_some() {
            return Err(tr!("Un enregistrement est déjà en cours.", "A recording is already in progress.", "Ya hay una grabación en curso.", "Es läuft bereits eine Aufnahme."));
        }
        let root = state.root();
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let (active, warnings) =
            ActiveRecording::start(&root, sources, title, &state.settings().user_name)?;
        let id = active.id.clone();
        *rec = Some(active);
        Ok(StartResult { id, warnings })
    })
    .await
    .inspect(|_| {
        let _ = app.emit("sessions-changed", ());
    })
}

#[tauri::command(async)]
fn record_status(state: State<AppState>) -> Option<RecordStatus> {
    state.recording.lock().unwrap().as_ref().map(|r| r.status())
}

#[tauri::command]
async fn stop_recording(app: AppHandle) -> R<SessionMeta> {
    let app2 = app.clone();
    let meta = blocking(move || {
        let state = app2.state::<AppState>();
        let active = state.recording.lock().unwrap().take().ok_or_else(|| tr!("Aucun enregistrement en cours.", "No recording in progress.", "No hay ninguna grabación en curso.", "Keine laufende Aufnahme."))?;
        let dir = active.dir.clone();
        let mut meta = active.stop();
        meta.dir = dir.to_string_lossy().into_owned();
        Ok(meta)
    })
    .await?;
    spawn_finalize(app, meta.clone());
    Ok(meta)
}

/// Encodage MP3 en arrière-plan, avec événements de progression.
fn spawn_finalize(app: AppHandle, meta: SessionMeta) {
    let state = app.state::<AppState>();
    if !state.busy.lock().unwrap().insert(meta.id.clone()) {
        return;
    }
    let s = state.settings();
    std::thread::spawn(move || {
        let id = meta.id.clone();
        let dir = PathBuf::from(&meta.dir);
        let mut last = -1.0f32;
        let res = finalize::finalize(&dir, meta.clone(), s.mix_bitrate, s.keep_wav, |p| {
            if p - last >= 0.01 || p >= 1.0 {
                last = p;
                let _ = app.emit("finalize-progress", json!({ "id": id, "progress": p }));
            }
        });
        if let Err(e) = res {
            let mut m = meta;
            m.status = Status::Failed;
            m.error = Some(e.clone());
            let _ = m.save(&dir);
            let _ = app.emit("app-error", json!({ "id": id, "error": e }));
        }
        app.state::<AppState>().busy.lock().unwrap().remove(&id);
        let _ = app.emit("sessions-changed", ());
    });
}

// ------------------------------------------------------------------ sessions

#[tauri::command]
async fn list_sessions(app: AppHandle) -> R<Vec<SessionMeta>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let current = state.recording.lock().unwrap().as_ref().map(|r| r.id.clone());
        let busy = state.busy.lock().unwrap().clone();
        let mut list = session::list(&state.root());
        for m in &mut list {
            m.interrupted = matches!(m.status, Status::Recording | Status::Finalizing)
                && Some(&m.id) != current.as_ref()
                && !busy.contains(&m.id);
        }
        Ok(list)
    })
    .await
}

#[tauri::command(async)]
fn recover_session(app: AppHandle, state: State<AppState>, id: String) -> R<()> {
    let dir = session::dir_of(&state.root(), &id)?;
    let meta = SessionMeta::load(&dir)?;
    spawn_finalize(app, meta);
    Ok(())
}

#[tauri::command(async)]
fn rename_session(app: AppHandle, state: State<AppState>, id: String, title: String) -> R<SessionMeta> {
    let dir = session::dir_of(&state.root(), &id)?;
    let mut meta = SessionMeta::load(&dir)?;
    meta.title = title.trim().to_string();
    meta.save(&dir)?;
    if let Some(tr) = transcribe::load(&dir) {
        transcribe::save(&dir, &meta, &tr)?;
    }
    sync_workspace(&app);
    Ok(meta)
}

#[tauri::command(async)]
fn delete_session(app: AppHandle, state: State<AppState>, id: String) -> R<()> {
    if state.busy.lock().unwrap().contains(&id) {
        return Err(tr!("Session en cours de traitement.", "This session is being processed.", "La sesión se está procesando.", "Diese Sitzung wird gerade verarbeitet."));
    }
    if state.recording.lock().unwrap().as_ref().map(|r| r.id == id).unwrap_or(false) {
        return Err(tr!("Session en cours d'enregistrement.", "This session is still recording.", "La sesión se está grabando.", "Diese Sitzung wird noch aufgenommen."));
    }
    let dir = session::dir_of(&state.root(), &id)?;
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    sync_workspace(&app);
    Ok(())
}

// ------------------------------------------------------------------ transcription

#[tauri::command]
/// `draft` : réglages pas encore enregistrés (test avant de connecter un moteur).
async fn check_engine(state: State<'_, AppState>, engine: String, draft: Option<Settings>) -> R<String> {
    let s = draft.unwrap_or_else(|| state.settings());
    transcribe::check_engine(Engine::parse(&engine)?, &s).await
}

#[tauri::command]
async fn list_models(state: State<'_, AppState>, engine: String, draft: Option<Settings>) -> R<Vec<String>> {
    let s = draft.unwrap_or_else(|| state.settings());
    transcribe::list_models(Engine::parse(&engine)?, &s).await
}

#[tauri::command(async)]
fn estimate_cost(state: State<AppState>, id: String, engine: String) -> R<Option<transcribe::pricing::Estimate>> {
    let dir = session::dir_of(&state.root(), &id)?;
    let meta = SessionMeta::load(&dir)?;
    Ok(transcribe::estimate(Engine::parse(&engine)?, &state.settings(), &meta))
}

#[tauri::command(async)]
fn transcribe_session(app: AppHandle, state: State<AppState>, id: String, engine: String, speakers: Option<u32>) -> R<()> {
    let speakers = speakers.filter(|&n| n > 0);
    let engine = Engine::parse(&engine)?;
    let dir = session::dir_of(&state.root(), &id)?;
    let mut meta = SessionMeta::load(&dir)?;
    if meta.status != Status::Ready {
        return Err(tr!("La session n'est pas prête (encodage non terminé).", "The session is not ready yet (encoding not finished).", "La sesión aún no está lista (codificación sin terminar).", "Die Sitzung ist noch nicht bereit (Kodierung läuft)."));
    }
    if !state.busy.lock().unwrap().insert(id.clone()) {
        return Err(tr!("Cette session est déjà en cours de traitement.", "This session is already being processed.", "Esta sesión ya se está procesando.", "Diese Sitzung wird bereits verarbeitet."));
    }
    let s = state.settings();
    tauri::async_runtime::spawn(async move {
        let app2 = app.clone();
        let id2 = id.clone();
        let progress = move |p: f32, stage: &str| {
            let _ = app2.emit("transcribe-progress", json!({ "id": id2, "progress": p, "stage": stage }));
        };
        let res = transcribe::transcribe_session(engine, &s, &dir, &mut meta, speakers, &progress).await;
        app.state::<AppState>().busy.lock().unwrap().remove(&id);
        match res {
            Ok(_) => {
                sync_workspace(&app);
                let _ = app.emit("transcribe-done", json!({ "id": id }));
            }
            Err(e) => {
                let _ = app.emit("transcribe-error", json!({ "id": id, "error": e }));
            }
        }
        let _ = app.emit("sessions-changed", ());
    });
    Ok(())
}

// ------------------------------------------------------------------ moteur local

#[derive(serde::Serialize)]
struct LocalModel {
    #[serde(flatten)]
    info: native::models::ModelInfo,
    label: &'static str,
    description: &'static str,
    installed: bool,
    recommended: bool,
}

#[derive(serde::Serialize)]
struct LocalStatus {
    hardware: native::hardware::Hardware,
    recommended: String,
    reason: String,
    /// Modèle effectivement utilisé (« auto » résolu).
    active: String,
    models: Vec<LocalModel>,
    downloading: Option<String>,
    models_dir: String,
}

#[tauri::command]
async fn local_status(state: State<'_, AppState>) -> R<LocalStatus> {
    let s = state.settings();
    let downloading = state.downloading.lock().unwrap().clone();
    blocking(move || {
        let hw = native::hardware();
        let rec = native::models::recommend(hw);
        Ok(LocalStatus {
            hardware: hw.clone(),
            recommended: rec.id.into(),
            reason: native::models::reason(hw),
            active: native::resolve_model(&s).id.into(),
            models: native::models::MODELS
                .iter()
                .map(|m| LocalModel { info: *m, label: m.label(), description: m.description(), installed: native::models::installed(m), recommended: m.id == rec.id })
                .collect(),
            downloading,
            models_dir: native::models::models_dir().to_string_lossy().into_owned(),
        })
    })
    .await
}

#[tauri::command(async)]
fn download_model(app: AppHandle, state: State<AppState>, id: String) -> R<()> {
    let m = native::models::get(&id).ok_or_else(|| tr!("Modèle inconnu", "Unknown model", "Modelo desconocido", "Unbekanntes Modell"))?;
    {
        let mut d = state.downloading.lock().unwrap();
        if d.is_some() {
            return Err(tr!("Un téléchargement est déjà en cours.", "A download is already in progress.", "Ya hay una descarga en curso.", "Es läuft bereits ein Download."));
        }
        *d = Some(id.clone());
    }
    tauri::async_runtime::spawn(async move {
        let app2 = app.clone();
        let id2 = id.clone();
        let res = native::models::download(m, move |received, total| {
            let _ = app2.emit("model-download", json!({ "id": id2, "received": received, "total": total }));
        })
        .await;
        *app.state::<AppState>().downloading.lock().unwrap() = None;
        let payload = match res {
            Ok(_) => json!({ "id": id, "done": true }),
            Err(e) => json!({ "id": id, "error": e }),
        };
        let _ = app.emit("model-download", payload);
    });
    Ok(())
}

#[tauri::command(async)]
fn cancel_download() {
    native::models::cancel_download();
}

#[tauri::command(async)]
fn delete_model(id: String) -> R<()> {
    let m = native::models::get(&id).ok_or_else(|| tr!("Modèle inconnu", "Unknown model", "Modelo desconocido", "Unbekanntes Modell"))?;
    native::unload();
    native::models::delete(m)
}

#[tauri::command(async)]
fn model_stats() -> Vec<native::stats::ModelStats> {
    native::stats::summary()
}

#[tauri::command(async)]
fn clear_stats() {
    native::stats::clear();
}

/// Audio d'un benchmark.
#[derive(serde::Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
enum BenchSource {
    Sample,
    Session(String),
    Dictation(String),
}

/// Benchmark d'un modèle installé : chargement à froid puis transcription de l'extrait livré,
/// des 3 premières minutes d'une session (piste d'application de préférence) ou d'une dictée.
#[tauri::command(async)]
fn benchmark_model(state: State<AppState>, dict: State<dictation::Dictation>, id: String, source: BenchSource) -> R<native::stats::Bench> {
    const MAX_SECONDS: usize = 180;
    let no_audio = || tr!("Aucune piste audio à transcrire.", "No audio track to transcribe.", "No hay pistas de audio para transcribir.", "Keine Audiospur zum Transkribieren.");
    let (mut audio, key, label) = match source {
        BenchSource::Sample => {
            let f = native::models::bench_sample().ok_or_else(|| tr!("Extrait de référence introuvable", "Reference sample not found", "Muestra de referencia no encontrada", "Referenzaufnahme nicht gefunden"))?;
            (transcribe::chunks::decode_mono_16k(&f)?, "sample".to_string(), String::new())
        }
        BenchSource::Session(sid) => {
            let dir = session::dir_of(&state.root(), &sid)?;
            let meta = SessionMeta::load(&dir)?;
            let track = meta.tracks.iter().filter(|t| t.mp3.is_some()).min_by_key(|t| t.kind == "mic").ok_or_else(no_audio)?;
            (transcribe::chunks::decode_mono_16k(&dir.join(track.mp3.as_ref().unwrap()))?, format!("session:{sid}"), meta.title.clone())
        }
        BenchSource::Dictation(did) => {
            let dir = dictation::history::dir_of(&dict.root, &did)?;
            let entry = dictation::history::Entry::load(&dir)?;
            let label: String = entry.text.chars().take(60).collect();
            (dictation::history::read_audio(&dir), format!("dictation:{did}"), label)
        }
    };
    if audio.is_empty() {
        return Err(no_audio());
    }
    audio.truncate(MAX_SECONDS * transcribe::chunks::SR as usize);
    native::bench(&state.settings(), &id, &audio, &key, &label)
}

#[tauri::command(async)]
fn engine_info() -> native::EngineInfo {
    native::engine_info()
}

#[tauri::command(async)]
fn unload_model() -> R<()> {
    native::force_unload()
}

#[tauri::command(async)]
fn get_transcript(state: State<AppState>, id: String) -> R<Option<Transcript>> {
    let dir = session::dir_of(&state.root(), &id)?;
    Ok(transcribe::load(&dir))
}

#[tauri::command(async)]
fn rename_speaker(state: State<AppState>, id: String, speaker: String, name: String) -> R<Transcript> {
    let dir = session::dir_of(&state.root(), &id)?;
    let meta = SessionMeta::load(&dir)?;
    let mut tr = transcribe::load(&dir).ok_or_else(|| tr!("Pas de transcription", "No transcript", "No hay transcripción", "Keine Transkription"))?;
    let sp = tr.speakers.iter_mut().find(|s| s.id == speaker).ok_or_else(|| tr!("Locuteur introuvable", "Speaker not found", "Hablante no encontrado", "Sprecher nicht gefunden"))?;
    sp.name = name.trim().to_string();
    transcribe::save(&dir, &meta, &tr)?;
    Ok(tr)
}

#[tauri::command(async)]
fn get_markdown(state: State<AppState>, id: String) -> R<String> {
    let dir = session::dir_of(&state.root(), &id)?;
    std::fs::read_to_string(dir.join(transcribe::TRANSCRIPT_MD)).map_err(|e| e.to_string())
}


// ------------------------------------------------------------------ Claude

/// Keeps `CLAUDE.md` and `meetings.md` up to date, only on a computer where Claude is installed.
fn sync_workspace(app: &AppHandle) {
    if claude::Status::detect().any() {
        let st = app.state::<AppState>();
        let _ = claude::workspace::sync(&st.root(), &l10n::user_name(&st.settings().user_name));
    }
}

#[tauri::command(async)]
fn claude_status() -> claude::Status {
    claude::Status::detect()
}

#[tauri::command(async)]
fn get_summary(state: State<AppState>, id: String) -> R<Option<String>> {
    Ok(claude::load_summary(&session::dir_of(&state.root(), &id)?))
}

/// Summarizes a session with the Claude Code CLI in the background: `summary-done` or `summary-error`.
#[tauri::command(async)]
fn summarize_session(app: AppHandle, state: State<AppState>, id: String) -> R<()> {
    let dir = session::dir_of(&state.root(), &id)?;
    if !claude::begin(&id) {
        return Ok(());
    }
    let _ = app.emit("summary-start", json!({ "id": id }));
    std::thread::spawn(move || {
        let res = claude::summarize(&dir);
        claude::end(&id);
        sync_workspace(&app);
        let _ = match res {
            Ok(_) => app.emit("summary-done", json!({ "id": id })),
            Err(e) => app.emit("summary-error", json!({ "id": id, "error": e })),
        };
    });
    Ok(())
}

/// Opens a Claude Code session about this meeting: Claude Desktop, else a terminal.
#[tauri::command(async)]
fn open_claude_chat(app: AppHandle, state: State<AppState>, id: String) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    let root = state.root();
    let dir = session::dir_of(&root, &id)?;
    let user = l10n::user_name(&state.settings().user_name);
    match claude::open_chat(&root, &user, &dir, &SessionMeta::load(&dir)?, &claude::Status::detect())? {
        claude::Chat::Link(url) => app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string()),
        claude::Chat::Terminal => Ok(()),
    }
}

/// Declares or removes Vocailo's MCP server in Claude Desktop's config, for the running exe.
fn sync_desktop_access(enabled: bool) -> R<bool> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    claude::desktop::set(enabled && claude::Status::detect().desktop, &exe)
}

// ------------------------------------------------------------------ dictée

#[tauri::command(async)]
fn dictation_list(d: State<dictation::Dictation>) -> Vec<dictation::history::Entry> {
    dictation::history::list(&d.root, &d.current())
}

#[tauri::command(async)]
fn dictation_delete(app: AppHandle, d: State<dictation::Dictation>, id: String) -> R<()> {
    if d.current().contains(&id) {
        return Err(tr!("Dictée en cours", "Dictation in progress", "Dictado en curso", "Diktat läuft"));
    }
    let dir = dictation::history::dir_of(&d.root, &id)?;
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    let _ = app.emit("dictation-history", ());
    Ok(())
}

/// Supprime tout l'historique (sauf la dictée en cours).
#[tauri::command(async)]
fn dictation_clear(app: AppHandle, d: State<dictation::Dictation>) -> R<()> {
    let keep = d.current();
    for e in dictation::history::list(&d.root, &keep) {
        if !keep.contains(&e.id) {
            let _ = std::fs::remove_dir_all(d.root.join(&e.id));
        }
    }
    let _ = app.emit("dictation-history", ());
    Ok(())
}

#[tauri::command]
async fn dictation_retry(app: AppHandle, id: String) -> R<dictation::history::Entry> {
    blocking(move || dictation::retry(&app, &id)).await
}

/// Démarre ou termine une dictée depuis l'interface (comme le raccourci bascule).
#[tauri::command(async)]
fn dictation_toggle(app: AppHandle) {
    dictation::toggle(&app);
}

#[tauri::command(async)]
fn dictation_cancel(app: AppHandle) {
    dictation::cancel(&app);
}

/// Raccourcis refusés par le système ("hold", "toggle").
#[tauri::command]
fn dictation_shortcut_conflicts(d: State<dictation::Dictation>) -> Vec<String> {
    d.conflicts.lock().unwrap().clone()
}

#[tauri::command(async)]
fn copy_text(text: String) -> R<()> {
    dictation::os::set_text(&text)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let settings_path = config_dir.join("settings.json");
            let default_rec_dir = app
                .path()
                .document_dir()
                .unwrap_or_else(|_| config_dir.clone())
                .join("Vocailo");
            let settings = Settings::load(&settings_path);
            l10n::set(l10n::Lang::parse(&settings.language));
            autostart::sync(settings.autostart);
            // Follows the exe if it moved; also undoes a removal by the uninstaller during an update.
            let _ = sync_desktop_access(settings.claude_desktop_access);
            // Lancée par Windows à l'ouverture de session : réduite dans la barre des tâches,
            // les raccourcis de dictée sont déjà actifs.
            if autostart::launched_at_login() {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.minimize();
                }
            }
            let models_dir = app.path().app_data_dir()?.join("models");
            icons::init(app.path().app_data_dir()?.join("icons"));
            native::models::cleanup_partial(&models_dir);
            native::models::init_dirs(models_dir, app.path().resource_dir()?);
            // Détection du matériel en tâche de fond (DXGI) pour un premier affichage instantané.
            std::thread::spawn(|| {
                native::hardware();
            });
            app.manage(AppState {
                settings_path,
                default_rec_dir,
                settings: Mutex::new(settings),
                recording: Mutex::new(None),
                busy: Mutex::new(HashSet::new()),
                downloading: Mutex::new(None),
            });
            dictation::init(app.handle(), app.path().app_data_dir()?.join("dictation"));
            dictation::register_shortcuts(app.handle());
            telemetry::spawn(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            recordings_dir,
            list_audio_apps,
            list_input_devices,
            start_recording,
            record_status,
            stop_recording,
            list_sessions,
            recover_session,
            rename_session,
            delete_session,
            check_engine,
            list_models,
            estimate_cost,
            transcribe_session,
            get_transcript,
            rename_speaker,
            get_markdown,
            claude_status,
            get_summary,
            summarize_session,
            open_claude_chat,
            local_status,
            download_model,
            cancel_download,
            delete_model,
            engine_info,
            model_stats,
            clear_stats,
            benchmark_model,
            unload_model,
            waveform,
            app_icon,
            dictation_list,
            dictation_delete,
            dictation_clear,
            dictation_retry,
            dictation_toggle,
            dictation_shortcut_conflicts,
            dictation_cancel,
            copy_text,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de Vocailo");
}
