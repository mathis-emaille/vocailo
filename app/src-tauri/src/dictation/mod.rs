//! Dictée : parler, puis le texte est collé là où se trouve le focus.
//!
//! - Raccourci « maintenir » : écoute tant qu'il est enfoncé, transcrit et colle au relâchement.
//!   Un appui bref (< 350 ms) verrouille l'écoute : un nouvel appui termine.
//! - Raccourci « bascule » : un appui démarre, le suivant transcrit et colle.
//! - Échap pendant l'écoute : annule.
//!
//! L'audio est écrit en tranches WAV de 5 s (en-tête mis à jour chaque seconde) : un plantage
//! fait perdre au plus une seconde. Les raccourcis et les actions passent par un seul thread
//! (`worker`), ce qui garde l'ordre appui / relâchement même si l'ouverture du micro prend du temps.
//! L'overlay est une fenêtre transparente, sans focus, qui suit le curseur de saisie.

pub mod history;
pub mod os;

use crate::audio::{self, CaptureCtx, Chunk, SourceSpec};
use crate::transcribe::{native, Engine};
use crate::AppState;
use history::{Entry, Status};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Durée d'une tranche audio sur disque.
pub const PART_SECONDS: u64 = 5;
const SR: u64 = 16_000;
/// Appui plus court : l'écoute reste verrouillée au relâchement.
const TAP: Duration = Duration::from_millis(350);
/// Dictée plus courte : ignorée (appui accidentel).
const MIN_AUDIO: f64 = 0.4;
pub const OVERLAY: &str = "dictation";
const OVERLAY_W: f64 = 380.0;
const OVERLAY_H: f64 = 120.0;
const ESCAPE: &str = "Escape";
/// Hauteur réservée à la pilule en haut de l'overlay (px logiques).
const PILL_ZONE: f64 = 84.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Hold,
    Toggle,
}

impl Mode {
    fn id(self) -> &'static str {
        match self {
            Mode::Hold => "hold",
            Mode::Toggle => "toggle",
        }
    }
}

enum Cmd {
    HoldDown,
    HoldUp,
    Toggle,
    Cancel,
}

/// Part du volume du PC conservée pendant l'écoute.
const DUCK_LEVEL: f32 = 0.2;

struct Active {
    id: String,
    dir: PathBuf,
    started: Instant,
    mode: Mode,
    target: isize,
    stop: Arc<AtomicBool>,
    capture: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<Result<(), String>>>,
    error: Arc<Mutex<Option<String>>>,
    /// Moteur local : empêche l'expiration du modèle de l'écoute à la fin de la transcription.
    hold: Option<native::Hold>,
    /// Moteur local : transcription au fil de l'eau (`native::Live`). Se termine quand l'écriture
    /// de l'audio s'arrête. `None` en résultat : annulée ou indisponible.
    live: Option<JoinHandle<Option<LiveResult>>>,
    /// Annulation : le thread `live` s'arrête sans transcrire la fin.
    live_cancel: Arc<AtomicBool>,
    /// Volume du PC baissé pendant l'écoute (réglage `dictation_duck`), remis à la destruction.
    duck: Option<os::Duck>,
}

type LiveResult = Result<(Vec<crate::transcribe::RawSeg>, native::stats::Timing), String>;

pub struct Dictation {
    pub root: PathBuf,
    tx: Mutex<Sender<Cmd>>,
    /// Dictée en cours d'écoute (id).
    listening: Mutex<Option<String>>,
    /// Dictées en cours de transcription.
    busy: Mutex<HashSet<String>>,
    /// Incrémenté à chaque changement d'état : un masquage différé obsolète est ignoré.
    gen: AtomicU64,
    /// Raccourcis refusés par le système au dernier enregistrement ("hold", "toggle").
    pub conflicts: Mutex<Vec<String>>,
}

impl Dictation {
    /// Dictées à ne jamais considérer comme interrompues ni supprimer.
    pub fn current(&self) -> Vec<String> {
        let mut v: Vec<String> = self.busy.lock().unwrap().iter().cloned().collect();
        v.extend(self.listening.lock().unwrap().clone());
        v
    }
}

#[derive(Serialize, Clone, Default)]
struct Event {
    /// starting, listening, transcribing, done, empty, cancelled, error, hidden
    phase: &'static str,
    mode: &'static str,
    elapsed: f64,
    level: f32,
    text: String,
    error: Option<String>,
}

fn emit(app: &AppHandle, ev: Event) {
    let _ = app.emit("dictation", ev);
}

fn history_changed(app: &AppHandle) {
    let _ = app.emit("dictation-history", ());
}

// ------------------------------------------------------------------ initialisation

pub fn init(app: &AppHandle, root: PathBuf) {
    let _ = std::fs::create_dir_all(&root);
    let (tx, rx) = mpsc::channel::<Cmd>();
    app.manage(Dictation { root, tx: Mutex::new(tx), listening: Mutex::new(None), busy: Mutex::new(HashSet::new()), gen: AtomicU64::new(0), conflicts: Mutex::new(Vec::new()) });

    let a = app.clone();
    std::thread::Builder::new()
        .name("dictation".into())
        .spawn(move || worker(a, rx))
        .expect("thread de dictée");

    if let Err(e) = create_overlay(app) {
        eprintln!("overlay de dictée indisponible : {e}");
    }

    // Purge de l'historique au démarrage, puis toutes les 10 minutes.
    let a = app.clone();
    std::thread::spawn(move || loop {
        purge(&a);
        std::thread::sleep(Duration::from_secs(600));
    });
}

pub fn purge(app: &AppHandle) {
    let d = app.state::<Dictation>();
    let retention = app.state::<AppState>().settings().dictation_retention_min;
    if history::purge(&d.root, retention, &d.current()) > 0 {
        history_changed(app);
    }
}

fn create_overlay(app: &AppHandle) -> tauri::Result<()> {
    let w = WebviewWindowBuilder::new(app, OVERLAY, WebviewUrl::App("index.html#dictation".into()))
        .title("Vocailo")
        .inner_size(OVERLAY_W, OVERLAY_H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()?;
    let _ = w.set_ignore_cursor_events(true);
    Ok(())
}

/// (Ré)enregistre les raccourcis globaux d'après les réglages. Un raccourci refusé (déjà pris par
/// une autre application) ne bloque pas l'enregistrement des réglages : il est noté dans
/// `conflicts` et signalé par l'événement `dictation-shortcuts`, que l'interface affiche sur le champ.
pub fn register_shortcuts(app: &AppHandle) {
    // Deux sauvegardes rapprochées s'exécutent en parallèle : sans verrou, la seconde trouverait
    // les raccourcis de la première encore enregistrés.
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap();
    let s = app.state::<AppState>().settings();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut conflicts = Vec::new();
    if s.dictation_enabled {
        let hold = if s.dictation_hold_on { s.dictation_hold.trim().to_string() } else { String::new() };
        let toggle = if s.dictation_toggle_on { s.dictation_toggle.trim().to_string() } else { String::new() };
        if !hold.is_empty() {
            let r = gs.on_shortcut(hold.as_str(), |app, _, e| {
                send(app, if e.state == ShortcutState::Pressed { Cmd::HoldDown } else { Cmd::HoldUp });
            });
            if let Err(e) = r {
                eprintln!("raccourci {hold} : {e}");
                conflicts.push("hold".to_string());
            }
        }
        if !toggle.is_empty() {
            if toggle.eq_ignore_ascii_case(&hold) {
                conflicts.push("toggle".to_string());
            } else if let Err(e) = gs.on_shortcut(toggle.as_str(), |app, _, e| {
                if e.state == ShortcutState::Pressed {
                    send(app, Cmd::Toggle);
                }
            }) {
                eprintln!("raccourci {toggle} : {e}");
                conflicts.push("toggle".to_string());
            }
        }
        if app.state::<Dictation>().listening.lock().unwrap().is_some() {
            register_escape(app);
        }
    }
    *app.state::<Dictation>().conflicts.lock().unwrap() = conflicts.clone();
    let _ = app.emit("dictation-shortcuts", conflicts);
}

fn send(app: &AppHandle, cmd: Cmd) {
    let _ = app.state::<Dictation>().tx.lock().unwrap().send(cmd);
}

/// Bouton « Dicter » de l'interface : même effet que le raccourci bascule.
pub fn toggle(app: &AppHandle) {
    send(app, Cmd::Toggle);
}

pub fn cancel(app: &AppHandle) {
    send(app, Cmd::Cancel);
}

fn register_escape(app: &AppHandle) {
    let _ = app.global_shortcut().on_shortcut(ESCAPE, |app, _, e| {
        if e.state == ShortcutState::Pressed {
            send(app, Cmd::Cancel);
        }
    });
}

fn unregister_escape(app: &AppHandle) {
    let _ = app.global_shortcut().unregister(ESCAPE);
}

// ------------------------------------------------------------------ boucle principale

fn worker(app: AppHandle, rx: mpsc::Receiver<Cmd>) {
    let mut active: Option<Active> = None;
    for cmd in rx {
        match cmd {
            Cmd::HoldDown => {
                if active.is_none() {
                    active = start(&app, Mode::Hold);
                } else if active.as_ref().is_some_and(|a| a.mode == Mode::Toggle) {
                    // Appui sur « maintenir » pendant une écoute verrouillée : on termine.
                    finish(&app, active.take().unwrap(), false);
                }
            }
            Cmd::HoldUp => {
                if let Some(a) = active.as_mut().filter(|a| a.mode == Mode::Hold) {
                    if a.started.elapsed() < TAP {
                        a.mode = Mode::Toggle;
                        emit(&app, Event { phase: "listening", mode: "toggle", ..Default::default() });
                    } else {
                        finish(&app, active.take().unwrap(), false);
                    }
                }
            }
            Cmd::Toggle => match active.take() {
                Some(a) => finish(&app, a, false),
                None => active = start(&app, Mode::Toggle),
            },
            Cmd::Cancel => {
                if let Some(a) = active.take() {
                    finish(&app, a, true);
                }
            }
        }
    }
}

fn start(app: &AppHandle, mode: Mode) -> Option<Active> {
    let d = app.state::<Dictation>();
    if !d.busy.lock().unwrap().is_empty() {
        // Une dictée est encore en cours de transcription : on le montre, sans en lancer une autre.
        emit(app, Event { phase: "transcribing", mode: mode.id(), ..Default::default() });
        return None;
    }
    let s = app.state::<AppState>().settings();
    let target = os::foreground();
    d.gen.fetch_add(1, Ordering::SeqCst);
    show_overlay(app, target);
    emit(app, Event { phase: "starting", mode: mode.id(), ..Default::default() });

    let now = chrono::Local::now();
    let id = now.format("%Y-%m-%d_%H-%M-%S-%3f").to_string();
    let dir = d.root.join(&id);
    let fail = |e: String| {
        emit(app, Event { phase: "error", mode: mode.id(), error: Some(e), ..Default::default() });
        hide_later(app, 2600);
        None
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return fail(e.to_string());
    }
    let entry = Entry { id: id.clone(), created_at: now.to_rfc3339(), duration_s: 0.0, status: Status::Recording, text: String::new(), error: None, mode: mode.id().into(), interrupted: false };
    if let Err(e) = entry.save(&dir) {
        return fail(e);
    }

    let stop = Arc::new(AtomicBool::new(false));
    let level = Arc::new(AtomicU32::new(0));
    let error = Arc::new(Mutex::new(None));
    let (tx, rx) = mpsc::channel::<Chunk>();
    let (ready_tx, ready_rx) = mpsc::channel();
    let started = Instant::now();

    // Moteur local : le modèle ne doit pas expirer pendant l'écoute, et il se charge pendant
    // que l'utilisateur parle (pas de démarrage à froid à la fin). La parole est transcrite
    // pendant l'écoute, bloc par bloc.
    let local = local_settings(&s);
    let hold = local.as_ref().map(|_| native::hold());
    let live_cancel = Arc::new(AtomicBool::new(false));
    let (live_tx, live) = match local {
        Some(ls) => {
            let (tx, rx) = mpsc::channel::<Vec<f32>>();
            let cancel = live_cancel.clone();
            (Some(tx), Some(std::thread::spawn(move || live_thread(ls, rx, cancel))))
        }
        None => (None, None),
    };

    let writer = {
        let (dir, level) = (dir.clone(), level.clone());
        std::thread::spawn(move || writer_thread(&dir, rx, level, live_tx))
    };
    let capture = {
        let (stop, error) = (stop.clone(), error.clone());
        let spec = SourceSpec::Mic { device_id: s.mic_device_id.clone() };
        std::thread::spawn(move || {
            let ctx = CaptureCtx { started, stop: &stop, tx };
            if let Err(e) = audio::capture_loop(&spec, ctx, ready_tx) {
                *error.lock().unwrap() = Some(e);
            }
        })
    };
    match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => {}
        other => {
            stop.store(true, Ordering::SeqCst);
            let _ = capture.join();
            let _ = writer.join();
            live_cancel.store(true, Ordering::SeqCst);
            let _ = std::fs::remove_dir_all(&dir);
            let e = match other {
                Ok(Err(e)) => e,
                _ => tr!("Le micro ne répond pas", "The microphone is not responding", "El micrófono no responde", "Das Mikrofon reagiert nicht"),
            };
            return fail(e);
        }
    }

    *d.listening.lock().unwrap() = Some(id.clone());
    register_escape(app);
    history_changed(app);

    // Niveau et chrono pour l'overlay, ~25 images par seconde.
    {
        let (app, stop, level) = (app.clone(), stop.clone(), level.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let mode = app.state::<Dictation>().listening.lock().unwrap().is_some();
                if !mode {
                    break;
                }
                emit(&app, Event { phase: "listening", mode: "", elapsed: started.elapsed().as_secs_f64(), level: f32::from_bits(level.swap(0, Ordering::Relaxed)), ..Default::default() });
                std::thread::sleep(Duration::from_millis(40));
            }
        });
    }
    emit(app, Event { phase: "listening", mode: mode.id(), ..Default::default() });
    if let Some(ls) = local_settings(&s) {
        std::thread::spawn(move || native::warm(&ls));
    }
    let duck = if s.dictation_duck { os::Duck::start(DUCK_LEVEL) } else { None };
    Some(Active { id, dir, started, mode, target, stop, capture: Some(capture), writer: Some(writer), error, hold, live, live_cancel, duck })
}

/// Arrête l'écoute. `cancel` : jette l'audio. Sinon transcrit puis colle, en tâche de fond.
fn finish(app: &AppHandle, mut a: Active, cancel: bool) {
    let d = app.state::<Dictation>();
    let duration = a.started.elapsed().as_secs_f64();
    a.stop.store(true, Ordering::SeqCst);
    drop(a.duck.take());
    if let Some(h) = a.capture.take() {
        let _ = h.join();
    }
    let write_err = match a.writer.take().map(|h| h.join()) {
        Some(Ok(Err(e))) => Some(e),
        _ => None,
    };
    *d.listening.lock().unwrap() = None;
    unregister_escape(app);
    d.gen.fetch_add(1, Ordering::SeqCst);
    let capture_err = a.error.lock().unwrap().clone();

    if cancel || duration < MIN_AUDIO {
        a.live_cancel.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_dir_all(&a.dir);
        emit(app, Event { phase: if cancel { "cancelled" } else { "empty" }, mode: a.mode.id(), ..Default::default() });
        hide_later(app, 900);
        history_changed(app);
        return;
    }

    let mut entry = Entry::load(&a.dir).unwrap_or_else(|_| Entry { id: a.id.clone(), created_at: chrono::Local::now().to_rfc3339(), duration_s: 0.0, status: Status::Recording, text: String::new(), error: None, mode: a.mode.id().into(), interrupted: false });
    entry.duration_s = duration;
    entry.status = Status::Transcribing;
    let _ = entry.save(&a.dir);
    if let Some(e) = capture_err.or(write_err) {
        eprintln!("dictée : {e}");
    }
    d.busy.lock().unwrap().insert(a.id.clone());
    emit(app, Event { phase: "transcribing", mode: a.mode.id(), elapsed: duration, ..Default::default() });
    history_changed(app);

    let app = app.clone();
    std::thread::spawn(move || {
        let t0 = Instant::now();
        let live = a.live.take().and_then(|h| h.join().ok().flatten()).map(|r| (r, t0));
        let res = transcribe_entry(&app, &a.dir, &mut entry, live);
        drop(a.hold.take()); // relance le délai d'expiration
        app.state::<Dictation>().busy.lock().unwrap().remove(&a.id);
        match res {
            Ok(text) if text.is_empty() => {
                let _ = std::fs::remove_dir_all(&a.dir);
                emit(&app, Event { phase: "empty", mode: a.mode.id(), ..Default::default() });
                hide_later(&app, 1400);
            }
            Ok(text) => {
                let restore = app.state::<AppState>().settings().dictation_restore_clipboard;
                os::restore_foreground(a.target);
                match os::paste(&text, restore) {
                    Ok(()) => emit(&app, Event { phase: "done", mode: a.mode.id(), text, ..Default::default() }),
                    Err(e) => {
                        let _ = os::set_text(&text);
                        emit(&app, Event { phase: "error", mode: a.mode.id(), text, error: Some(e), ..Default::default() });
                    }
                }
                hide_later(&app, 1800);
            }
            Err(e) => {
                emit(&app, Event { phase: "error", mode: a.mode.id(), error: Some(e), ..Default::default() });
                hide_later(&app, 3500);
            }
        }
        history_changed(&app);
    });
}

/// Transcrit l'audio d'une entrée et enregistre le résultat. Renvoie le texte.
/// `live` : résultat de la transcription faite pendant l'écoute, et l'instant de fin de l'écoute.
/// En échec, l'audio enregistré est transcrit d'un bloc.
fn transcribe_entry(app: &AppHandle, dir: &Path, entry: &mut Entry, live: Option<(LiveResult, Instant)>) -> Result<String, String> {
    let s = app.state::<AppState>().settings();
    let live = match live {
        Some((Ok((segs, t)), t0)) => {
            native::stats::record_run(native::stats::Kind::Dictation, &t, Some(t0.elapsed().as_millis() as u64));
            if entry.duration_s <= 0.0 {
                entry.duration_s = t.audio_s;
            }
            Some(segs)
        }
        Some((Err(e), _)) => {
            eprintln!("dictée au fil de l'eau : {e}, reprise depuis l'audio enregistré");
            None
        }
        None => None,
    };
    let res = match live {
        Some(segs) => Ok(segs),
        None => {
            let audio = history::read_audio(dir);
            if entry.duration_s <= 0.0 {
                entry.duration_s = audio.len() as f64 / SR as f64;
            }
            run_engine(&s, dir, &audio)
        }
    };
    match res {
        Ok(segs) => {
            let text = join(segs.iter().map(|r| r.text.as_str()));
            entry.text = text.clone();
            entry.status = Status::Done;
            entry.error = None;
            if !text.is_empty() {
                entry.save(dir)?;
            }
            Ok(text)
        }
        Err(e) => {
            entry.status = Status::Failed;
            entry.error = Some(e.clone());
            let _ = entry.save(dir);
            Err(e)
        }
    }
}

/// Réglages du moteur local pour la dictée (modèle propre à la dictée s'il est choisi),
/// `None` si la dictée passe par un moteur externe.
fn local_settings(s: &crate::settings::Settings) -> Option<crate::settings::Settings> {
    if Engine::parse(&s.dictation_engine).unwrap_or(Engine::Local) != Engine::Local {
        return None;
    }
    let mut s = s.clone();
    if !s.dictation_local_model.trim().is_empty() {
        s.local_model = s.dictation_local_model.clone();
    }
    Some(s)
}

/// Transcrit avec le moteur choisi pour la dictée. Moteur externe : l'audio est d'abord encodé
/// en MP3 (`audio.mp3`, gardé avec l'entrée), le format attendu par tous les moteurs.
fn run_engine(s: &crate::settings::Settings, dir: &Path, audio: &[f32]) -> Result<Vec<crate::transcribe::RawSeg>, String> {
    if let Some(s) = local_settings(s) {
        let t0 = std::time::Instant::now();
        let (segs, t) = native::transcribe_pcm(&s, audio, false, None, &|_, _| {})?;
        native::stats::record_run(native::stats::Kind::Dictation, &t, Some(t0.elapsed().as_millis() as u64));
        return Ok(segs);
    }
    let engine = Engine::parse(&s.dictation_engine).unwrap_or(Engine::Local);
    let file = dir.join("audio.mp3");
    crate::finalize::write_mp3(&file, audio, SR as u32, 64)?;
    let seconds = audio.len() as f64 / SR as f64;
    tauri::async_runtime::block_on(crate::transcribe::transcribe_dictation(engine, s, &file, seconds))
}

/// Assemble les morceaux transcrits en un texte prêt à coller.
fn join<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    parts.map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Transcrit de nouveau une dictée (interrompue ou en échec), sans coller. Bloquant.
pub fn retry(app: &AppHandle, id: &str) -> Result<Entry, String> {
    let d = app.state::<Dictation>();
    let dir = history::dir_of(&d.root, id)?;
    if d.current().iter().any(|x| x == id) {
        return Err(tr!("Dictée en cours", "Dictation in progress", "Dictado en curso", "Diktat läuft"));
    }
    let mut entry = Entry::load(&dir)?;
    d.busy.lock().unwrap().insert(id.to_string());
    entry.status = Status::Transcribing;
    let _ = entry.save(&dir);
    history_changed(app);
    let res = transcribe_entry(app, &dir, &mut entry, None);
    d.busy.lock().unwrap().remove(id);
    if matches!(res, Ok(ref t) if t.is_empty()) {
        entry.status = Status::Failed;
        entry.error = Some(tr!("Aucune parole détectée", "No speech detected", "No se detectó voz", "Keine Sprache erkannt"));
        let _ = entry.save(&dir);
    }
    history_changed(app);
    res.map(|_| entry)
}

// ------------------------------------------------------------------ écriture audio

/// Transcrit l'audio reçu pendant l'écoute (`native::Live`). L'audio arrive par le canal jusqu'à
/// la fin de l'écriture. Une erreur arrête ce suivi : la fin de dictée reprendra depuis le disque.
fn live_thread(s: crate::settings::Settings, rx: mpsc::Receiver<Vec<f32>>, cancel: Arc<AtomicBool>) -> Option<LiveResult> {
    let mut live = match native::Live::new(&s) {
        Ok(l) => Some(l),
        Err(e) => return Some(Err(e)),
    };
    let mut failed = None;
    for pcm in rx {
        if cancel.load(Ordering::SeqCst) {
            return None;
        }
        if let Some(l) = live.as_mut() {
            if let Err(e) = l.push(&pcm) {
                failed = Some(e);
                live = None;
            }
        }
    }
    if cancel.load(Ordering::SeqCst) {
        return None;
    }
    match (live, failed) {
        (Some(l), _) => Some(l.finish()),
        (None, e) => Some(Err(e.unwrap_or_default())),
    }
}

/// Reçoit l'audio du micro (48 kHz), le ramène à 16 kHz et l'écrit en tranches de 5 s.
/// `live` reçoit le même audio, tel qu'il est relu du disque (16 bits).
fn writer_thread(dir: &Path, rx: mpsc::Receiver<Chunk>, level: Arc<AtomicU32>, live: Option<Sender<Vec<f32>>>) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 1, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let ratio = (audio::SAMPLE_RATE as u64 / SR) as usize;
    let per_part = SR * PART_SECONDS;
    let mut part = 0u32;
    let open = |n: u32| hound::WavWriter::create(dir.join(format!("part-{n:03}.wav")), spec).map_err(|e| e.to_string());
    let mut w = open(part)?;
    let mut in_part = 0u64;
    let mut acc = 0f32;
    let mut acc_n = 0usize;
    let mut last_flush = Instant::now();

    for chunk in rx {
        let mut peak = 0f32;
        let mut out = Vec::with_capacity(chunk.samples.len() / ratio + 1);
        for &x in &chunk.samples {
            peak = peak.max(x.abs());
            acc += x;
            acc_n += 1;
            if acc_n < ratio {
                continue;
            }
            let v = (acc / ratio as f32).clamp(-1.0, 1.0);
            acc = 0.0;
            acc_n = 0;
            let q = (v * 32767.0) as i16;
            w.write_sample(q).map_err(|e| e.to_string())?;
            out.push(q as f32 / 32768.0);
            in_part += 1;
            if in_part >= per_part {
                // Tranche pleine : fermée proprement, la suivante commence.
                w.finalize().map_err(|e| e.to_string())?;
                part += 1;
                w = open(part)?;
                in_part = 0;
                last_flush = Instant::now();
            }
        }
        if let Some(tx) = &live {
            let _ = tx.send(out);
        }
        level.fetch_max(peak.min(1.0).to_bits(), Ordering::Relaxed);
        if last_flush.elapsed() >= Duration::from_secs(1) {
            w.flush().map_err(|e| e.to_string())?;
            last_flush = Instant::now();
        }
    }
    w.finalize().map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ overlay

fn show_overlay(app: &AppHandle, target: isize) {
    let Some(w) = app.get_webview_window(OVERLAY) else { return };
    if let Some(a) = os::anchor() {
        let mon = w.available_monitors().ok().and_then(|ms| {
            ms.into_iter().find(|m| {
                let (p, s) = (m.position(), m.size());
                a.x >= p.x && a.x < p.x + s.width as i32 && a.y >= p.y - 1 && a.y <= p.y + s.height as i32
            })
        });
        let scale = mon.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
        let (ww, wh) = ((OVERLAY_W * scale) as i32, (OVERLAY_H * scale) as i32);
        let _ = w.set_size(PhysicalSize::new(ww as u32, wh as u32));
        let mut x = a.x - ww / 2;
        // La pilule occupe le haut de l'overlay (le reste est transparent et laisse passer les
        // clics) : sous le curseur de saisie, ou posée au-dessus du bas de la fenêtre active.
        let mut y = if a.caret { a.y + (6.0 * scale) as i32 } else { a.y - (PILL_ZONE * scale) as i32 };
        if let Some(m) = &mon {
            let area = m.work_area();
            let (p, s) = (area.position, area.size);
            x = x.clamp(p.x, p.x + s.width as i32 - ww);
            if a.caret && y + wh > p.y + s.height as i32 {
                // Pas la place sous le curseur : au-dessus.
                y = a.y - ((PILL_ZONE + 24.0) * scale) as i32;
            }
            y = y.clamp(p.y, p.y + s.height as i32 - wh);
        }
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
    let _ = w.set_always_on_top(true);
    os::restore_foreground(target);
}

/// Masque l'overlay après `ms`, sauf si l'état a changé entre-temps.
fn hide_later(app: &AppHandle, ms: u64) {
    let app = app.clone();
    let gen = app.state::<Dictation>().gen.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let d = app.state::<Dictation>();
        if d.gen.load(Ordering::SeqCst) != gen || d.listening.lock().unwrap().is_some() {
            return;
        }
        emit(&app, Event { phase: "hidden", ..Default::default() });
        // Laisse l'animation de sortie se jouer.
        std::thread::sleep(Duration::from_millis(260));
        if d.gen.load(Ordering::SeqCst) == gen {
            if let Some(w) = app.get_webview_window(OVERLAY) {
                let _ = w.hide();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_segments() {
        assert_eq!(join([" Bonjour, ", "", "ça va ?"].into_iter()), "Bonjour, ça va ?");
    }
}
