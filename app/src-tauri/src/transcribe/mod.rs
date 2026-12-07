//! Transcription d'une session : chaque piste est transcrite séparément, avec diarisation.
//! - piste micro : une seule voix = l'utilisateur ; plusieurs voix (réunion en présentiel) =
//!   des intervenants, aucune n'est l'utilisateur ;
//! - pistes d'applis / système : « Intervenant 1 », « Intervenant 2 »...
//! Le nombre de voix imposé est un total pour toute la session.
//! Les segments sont ensuite fusionnés chronologiquement et rendus en Markdown.

pub(crate) mod chunks;
mod cloud;
pub mod markdown;
pub mod native;
pub mod pricing;
mod server;

use crate::session::{SessionMeta, TranscriptInfo};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const TRANSCRIPT_JSON: &str = "transcript.json";
pub const TRANSCRIPT_MD: &str = "transcript.md";

/// Segment brut renvoyé par un moteur, relatif au début de la piste.
#[derive(Debug, Clone, Deserialize)]
pub struct RawSeg {
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub speaker: Option<String>,
    pub text: String,
    #[serde(default)]
    pub lang: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    pub track: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub speaker: String,
    pub text: String,
    #[serde(default)]
    pub lang: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transcript {
    pub engine: String,
    pub created_at: String,
    pub speakers: Vec<Speaker>,
    pub segments: Vec<Segment>,
    /// Coût réel (API cloud), calculé d'après l'usage renvoyé par le fournisseur.
    #[serde(default)]
    pub cost: Option<pricing::Cost>,
    /// Mesures de cette transcription (absentes des transcriptions antérieures).
    #[serde(default)]
    pub stats: Option<RunStats>,
}

/// Temps d'une transcription de session, toutes pistes confondues.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunStats {
    /// Durée totale, attente du fournisseur ou chargement du modèle compris.
    pub elapsed_ms: u64,
    /// Audio traité (somme des pistes).
    pub audio_s: f64,
    /// Moteur local seulement.
    #[serde(default)]
    pub gpu: Option<bool>,
    #[serde(default)]
    pub load_ms: Option<u64>,
    #[serde(default)]
    pub stages: Option<native::stats::Stages>,
    #[serde(default)]
    pub words: u32,
}

/// Nombre de voix indiqué à un moteur pour une piste.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Count {
    Auto,
    Exact(u32),
    AtMost(u32),
}

impl Count {
    fn exact(self) -> Option<u32> {
        match self {
            Count::Exact(n) => Some(n),
            _ => None,
        }
    }
    fn at_most(self) -> Option<u32> {
        match self {
            Count::Exact(n) | Count::AtMost(n) => Some(n),
            Count::Auto => None,
        }
    }

    /// Consigne par piste pour un moteur qui diarise chaque piste seule : un total de `total`
    /// voix sur `tracks` pistes laisse au plus `total - (tracks - 1)` voix à chacune.
    fn per_track(total: Option<u32>, tracks: usize) -> Self {
        match total {
            None => Count::Auto,
            Some(n) if tracks <= 1 => Count::Exact(n),
            Some(n) => Count::AtMost(n.saturating_sub(tracks as u32 - 1).max(1)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Engine {
    Local,
    Remote,
    Deepgram,
    ElevenLabs,
    OpenAI,
}

impl Engine {
    pub fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "local" => Engine::Local,
            "remote" => Engine::Remote,
            "deepgram" => Engine::Deepgram,
            "elevenlabs" => Engine::ElevenLabs,
            "openai" => Engine::OpenAI,
            _ => return Err(tr!("Moteur inconnu : {s}", "Unknown engine: {s}", "Motor desconocido: {s}", "Unbekannte Engine: {s}")),
        })
    }
    pub fn label(&self) -> &'static str {
        match self {
            Engine::Local => "Local",
            Engine::Remote => crate::l10n::lang().pick(["Serveur distant", "Remote server", "Servidor remoto", "Entfernter Server"]),
            Engine::Deepgram => "Deepgram",
            Engine::ElevenLabs => "ElevenLabs",
            Engine::OpenAI => "OpenAI",
        }
    }
}

/// Transcrit un fichier audio avec le moteur choisi.
async fn transcribe_file(
    engine: Engine,
    s: &Settings,
    file: &Path,
    diarize: bool,
    speakers: Count,
    audio_seconds: f64,
    // Moteur local : diarisation déjà lancée en fond pour cette piste.
    pre: Option<native::Prefetch>,
    progress: &(dyn Fn(f32, &str) + Send + Sync),
) -> Result<(Vec<RawSeg>, Option<pricing::Cost>, Option<native::stats::Timing>), String> {
    let none = |(r, c)| (r, c, None);
    match engine {
        // Calcul lourd et bloquant : on libère le thread async le temps du traitement.
        Engine::Local => {
            let diar = match pre {
                Some(p) => native::Diar::Pre(p),
                None if diarize => native::Diar::Run(speakers.exact()),
                None => native::Diar::Off,
            };
            let (r, t) = tokio::task::block_in_place(|| native::transcribe_with(s, file, diar, progress))?;
            native::stats::record_run(native::stats::Kind::Session, &t, None);
            Ok((r, None, Some(t)))
        }
        Engine::Remote => {
            if s.remote_url.trim().is_empty() {
                return Err(tr!("Aucune URL de serveur distant configurée (Réglages).", "No remote server URL set (Settings).", "No hay URL de servidor remoto configurada (Ajustes).", "Keine Server-URL festgelegt (Einstellungen)."));
            }
            Ok(none((server::transcribe(&s.remote_url, &s.remote_token, file, diarize, speakers, progress).await?, None)))
        }
        Engine::Deepgram => cloud::deepgram(s, file, diarize, audio_seconds).await.map(|(r, c)| none((r, Some(c)))),
        Engine::ElevenLabs => cloud::elevenlabs(s, file, diarize, speakers, audio_seconds).await.map(|(r, c)| none((r, Some(c)))),
        Engine::OpenAI => cloud::openai(s, file, diarize, audio_seconds, progress).await.map(|(r, c)| none((r, Some(c)))),
    }
}

/// Transcrit une dictée (MP3 mono, une seule voix) avec un moteur externe.
pub async fn transcribe_dictation(engine: Engine, s: &Settings, file: &Path, seconds: f64) -> Result<Vec<RawSeg>, String> {
    transcribe_file(engine, s, file, false, Count::Auto, seconds, None, &|_, _| {}).await.map(|(r, _, _)| r)
}

pub async fn list_models(engine: Engine, s: &Settings) -> Result<Vec<String>, String> {
    cloud::list_models(engine, s).await
}

pub fn estimate(engine: Engine, s: &Settings, meta: &SessionMeta) -> Option<pricing::Estimate> {
    let n = meta.tracks.iter().filter(|t| t.mp3.is_some()).count();
    pricing::estimate(engine, s, &vec![meta.duration_s / 60.0; n])
}

pub async fn check_engine(engine: Engine, s: &Settings) -> Result<String, String> {
    match engine {
        Engine::Local => native::status(s),
        Engine::Remote => server::health(&s.remote_url, &s.remote_token).await,
        // Appel réel au fournisseur : une clé invalide est refusée ici, pas à la transcription.
        Engine::Deepgram | Engine::ElevenLabs | Engine::OpenAI => cloud::verify_key(engine, s).await,
    }
}

/// Transcrit toutes les pistes d'une session et écrit transcript.json + transcript.md.
pub async fn transcribe_session(
    engine: Engine,
    s: &Settings,
    dir: &Path,
    meta: &mut SessionMeta,
    // Nombre total de voix de la session (toutes pistes), None = détection automatique.
    num_speakers: Option<u32>,
    progress: &(dyn Fn(f32, &str) + Send + Sync),
) -> Result<Transcript, String> {
    let tracks: Vec<_> = meta.tracks.iter().filter(|t| t.mp3.is_some()).cloned().collect();
    if tracks.is_empty() {
        return Err(tr!("Aucune piste audio à transcrire.", "No audio track to transcribe.", "No hay pistas de audio para transcribir.", "Keine Audiospur zum Transkribieren."));
    }
    let mut speakers: Vec<Speaker> = Vec::new();
    let mut segments: Vec<Segment> = Vec::new();
    let mut spk_map: HashMap<(String, String), String> = HashMap::new();
    let mut total_cost: Option<pricing::Cost> = None;
    let n = tracks.len() as f32;
    let started = std::time::Instant::now();
    let mut run = RunStats::default();
    // Moteur local : téléchargement à la demande des modèles de diarisation (au premier usage),
    // puis diarisation de toutes les pistes en fond, pendant la transcription des premières.
    let mut pre: HashMap<String, native::Prefetch> = HashMap::new();
    if engine == Engine::Local && native::status(s).is_ok() {
        if !native::models::diarization_installed() {
            let label = tr!(
                "téléchargement des modèles de voix",
                "downloading voice models",
                "descargando modelos de voz",
                "Stimmmodelle werden heruntergeladen"
            );
            progress(0.01, &label);
            if let Err(e) = native::models::ensure_diarization(|done, total| {
                let frac = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                let pct = (frac * 100.0).round() as u32;
                progress(0.01 + 0.04 * frac, &format!("{label} ({pct} %)"));
            })
            .await
            {
                eprintln!("téléchargement diarisation impossible ({e}), transcription sans locuteurs");
            }
        }
        if native::models::diarization_installed() {
            let files: Vec<_> = tracks.iter().map(|t| dir.join(t.mp3.as_ref().unwrap())).collect();
            for (t, p) in tracks.iter().zip(native::prefetch_session(&files, num_speakers)) {
                pre.insert(t.id.clone(), p);
            }
        }
    }
    // Moteurs qui diarisent chaque piste seule : le total devient un maximum par piste.
    // Le moteur local sans préchargement (modèles absents) ne diarise pas : la consigne n'a pas d'effet.
    let per_track = Count::per_track(num_speakers, tracks.len());

    for (i, t) in tracks.iter().enumerate() {
        let file = dir.join(t.mp3.as_ref().unwrap());
        let is_mic = t.kind == "mic";
        let base = i as f32 / n;
        let label = t.label.clone();
        let p = move |f: f32, stage: &str| progress(base + f / n, &format!("{label} · {stage}"));
        p(0.0, &tr!("envoi", "uploading", "enviando", "Hochladen"));
        let (raw, cost, timing) = transcribe_file(engine, s, &file, true, per_track, meta.duration_s, pre.remove(&t.id), &p)
            .await
            .map_err(|e| {
                let l = &t.label;
                tr!("{l} : {e}", "{l}: {e}", "{l}: {e}", "{l}: {e}")
            })?;
        if let Some(c) = cost {
            total_cost.get_or_insert_with(Default::default).add(&c);
        }
        run.audio_s += timing.as_ref().map_or(meta.duration_s, |t| t.audio_s);
        if let Some(t) = timing {
            run.gpu = Some(t.gpu);
            if let Some(l) = t.load_ms {
                *run.load_ms.get_or_insert(0) += l;
            }
            run.stages.get_or_insert_with(Default::default).add(&t.stages);
        }
        run.words += raw.iter().map(|r| native::stats::count_words(&r.text)).sum::<u32>();

        // Micro avec une seule voix : l'utilisateur. Plusieurs voix (réunion en présentiel) :
        // rien ne dit laquelle est l'utilisateur, toutes sont des intervenants (renommables).
        let me = is_mic && voices(&raw) <= 1;
        for r in raw {
            let text = r.text.trim().to_string();
            if text.is_empty() {
                continue;
            }
            let speaker = if me {
                let id = format!("{}_me", t.id);
                if !speakers.iter().any(|sp| sp.id == id) {
                    speakers.push(Speaker { id: id.clone(), name: crate::l10n::user_name(&s.user_name), track: t.id.clone() });
                }
                id
            } else {
                let key = (t.id.clone(), r.speaker.clone().unwrap_or_default());
                spk_map
                    .entry(key)
                    .or_insert_with(|| {
                        let n = speakers.iter().filter(|sp| !sp.id.ends_with("_me")).count() + 1;
                        let id = format!("{}_s{n}", t.id);
                        // Sans diarisation, toute la piste = un « locuteur » nommé d'après l'appli
                        // (ex. « Discord ») : exact pour un appel à deux, groupé sinon.
                        let name = if r.speaker.is_none() { t.label.clone() } else { tr!("Intervenant {n}", "Speaker {n}", "Hablante {n}", "Sprecher {n}") };
                        speakers.push(Speaker { id: id.clone(), name, track: t.id.clone() });
                        id
                    })
                    .clone()
            };
            segments.push(Segment { start: r.start, end: r.end, speaker, text, lang: r.lang });
        }
    }
    segments.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));

    let model = if engine == Engine::Local { native::resolve_model(s).label().to_string() } else { pricing::model_for(engine, s) };
    let tr = Transcript {
        engine: if model.is_empty() { engine.label().into() } else { format!("{} ({model})", engine.label()) },
        cost: total_cost,
        stats: Some(RunStats { elapsed_ms: started.elapsed().as_millis() as u64, ..run }),
        created_at: chrono::Local::now().to_rfc3339(),
        speakers,
        segments,
    };
    save(dir, meta, &tr)?;
    meta.transcript = Some(TranscriptInfo { engine: tr.engine.clone(), created_at: tr.created_at.clone() });
    meta.save(dir)?;
    progress(1.0, &tr!("terminé", "done", "terminado", "fertig"));
    Ok(tr)
}

/// Nombre de voix distinctes qui disent quelque chose sur une piste.
fn voices(raw: &[RawSeg]) -> usize {
    raw.iter().filter(|r| !r.text.trim().is_empty()).filter_map(|r| r.speaker.as_deref()).collect::<std::collections::HashSet<_>>().len()
}

pub fn save(dir: &Path, meta: &SessionMeta, tr: &Transcript) -> Result<(), String> {
    let json = serde_json::to_string_pretty(tr).map_err(|e| e.to_string())?;
    crate::session::write_sys_file(dir, TRANSCRIPT_JSON, json.as_bytes())?;
    std::fs::write(dir.join(TRANSCRIPT_MD), markdown::render(meta, tr)).map_err(|e| e.to_string())
}

pub fn load(dir: &Path) -> Option<Transcript> {
    let s = std::fs::read_to_string(crate::session::find_sys_file(dir, TRANSCRIPT_JSON)?).ok()?;
    serde_json::from_str(&s).ok()
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(60 * 60))
        .build()
        .expect("client HTTP")
}

async fn read_file(file: &Path) -> Result<Vec<u8>, String> {
    tokio::fs::read(file).await.map_err(|e| {
        let f = file.display();
        tr!("Lecture de {f} : {e}", "Reading {f}: {e}", "Lectura de {f}: {e}", "Lesen von {f}: {e}")
    })
}

async fn check_status(resp: reqwest::Response) -> Result<reqwest::Response, String> {
    if resp.status().is_success() {
        return Ok(resp);
    }
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let body: String = body.chars().take(500).collect();
    Err(format!("HTTP {status} : {body}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_becomes_a_per_track_bound() {
        assert_eq!(Count::per_track(None, 2), Count::Auto);
        assert_eq!(Count::per_track(Some(4), 1), Count::Exact(4));
        assert_eq!(Count::per_track(Some(4), 2), Count::AtMost(3));
        assert_eq!(Count::per_track(Some(1), 3), Count::AtMost(1));
    }

    #[test]
    fn counts_voices_that_speak() {
        let seg = |sp: Option<&str>, text: &str| RawSeg { start: 0.0, end: 1.0, speaker: sp.map(Into::into), text: text.into(), lang: None };
        assert_eq!(voices(&[seg(Some("a"), "x"), seg(Some("a"), "y")]), 1);
        assert_eq!(voices(&[seg(Some("a"), "x"), seg(Some("b"), "y")]), 2);
        // Une voix sans texte ne compte pas, une piste non diarisée non plus.
        assert_eq!(voices(&[seg(Some("a"), "x"), seg(Some("b"), " ")]), 1);
        assert_eq!(voices(&[seg(None, "x")]), 0);
    }
}
