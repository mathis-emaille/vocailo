//! Moteurs cloud (payants, clé API de l'utilisateur). Tous gèrent nativement
//! la détection de langue et le mélange français/anglais.

use super::pricing::{self, Cost, OpenAIUsage};
use super::{check_status, http, read_file, Engine, RawSeg};
use crate::settings::Settings;
use serde::Deserialize;
use std::path::Path;

fn file_part(bytes: Vec<u8>, file: &Path) -> reqwest::multipart::Part {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    reqwest::multipart::Part::bytes(bytes).file_name(name).mime_str("audio/mpeg").unwrap()
}

// ---------------------------------------------------------------- Deepgram

#[derive(Deserialize)]
struct DgResp {
    #[serde(default)]
    metadata: Option<DgMeta>,
    results: DgResults,
}
#[derive(Deserialize)]
struct DgMeta {
    #[serde(default)]
    duration: Option<f64>,
}
#[derive(Deserialize)]
struct DgResults {
    #[serde(default)]
    utterances: Vec<DgUtt>,
}
#[derive(Deserialize)]
struct DgUtt {
    start: f64,
    end: f64,
    transcript: String,
    #[serde(default)]
    speaker: Option<u32>,
    #[serde(default)]
    languages: Vec<String>,
}

pub async fn deepgram(s: &Settings, file: &Path, diarize: bool, audio_seconds: f64) -> Result<(Vec<RawSeg>, Cost), String> {
    if s.deepgram_key.trim().is_empty() {
        return Err(tr!("Clé API Deepgram manquante (Réglages).", "Missing Deepgram API key (Settings).", "Falta la clave API de Deepgram (Ajustes).", "Deepgram-API-Schlüssel fehlt (Einstellungen)."));
    }
    let model = if s.deepgram_model.trim().is_empty() { "nova-3" } else { s.deepgram_model.trim() };
    let bytes = read_file(file).await?;
    let resp = http()
        .post("https://api.deepgram.com/v1/listen")
        .query(&[
            ("model", model),
            ("language", "multi"),
            ("smart_format", "true"),
            ("punctuate", "true"),
            ("utterances", "true"),
            ("diarize", if diarize { "true" } else { "false" }),
        ])
        .header("Authorization", format!("Token {}", s.deepgram_key.trim()))
        .header("Content-Type", "audio/mpeg")
        .body(bytes)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let r: DgResp = check_status(resp).await?.json().await.map_err(|e| e.to_string())?;
    let secs = r.metadata.as_ref().and_then(|m| m.duration).unwrap_or(audio_seconds);
    let cost = pricing::by_duration(Engine::Deepgram, s, secs);
    let segs = r.results
        .utterances
        .into_iter()
        .map(|u| RawSeg {
            start: u.start,
            end: u.end,
            speaker: u.speaker.map(|n| n.to_string()),
            text: u.transcript,
            lang: u.languages.into_iter().next(),
        })
        .collect();
    Ok((segs, cost))
}

// ---------------------------------------------------------------- ElevenLabs

#[derive(Deserialize)]
struct ElResp {
    #[serde(default)]
    language_code: Option<String>,
    #[serde(default)]
    words: Vec<ElWord>,
}
#[derive(Deserialize)]
struct ElWord {
    text: String,
    #[serde(default)]
    start: Option<f64>,
    #[serde(default)]
    end: Option<f64>,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    speaker_id: Option<String>,
}

pub async fn elevenlabs(s: &Settings, file: &Path, diarize: bool, speakers: super::Count, audio_seconds: f64) -> Result<(Vec<RawSeg>, Cost), String> {
    if s.elevenlabs_key.trim().is_empty() {
        return Err(tr!("Clé API ElevenLabs manquante (Réglages).", "Missing ElevenLabs API key (Settings).", "Falta la clave API de ElevenLabs (Ajustes).", "ElevenLabs-API-Schlüssel fehlt (Einstellungen)."));
    }
    let model = if s.elevenlabs_model.trim().is_empty() { "scribe_v2" } else { s.elevenlabs_model.trim() };
    let mut form = reqwest::multipart::Form::new()
        .text("model_id", model.to_string())
        .text("diarize", diarize.to_string())
        .text("tag_audio_events", "false")
        .text("timestamps_granularity", "word")
        .part("file", file_part(read_file(file).await?, file));
    // Pour ElevenLabs, `num_speakers` est un maximum.
    if let (true, Some(n)) = (diarize, speakers.at_most()) {
        form = form.text("num_speakers", n.to_string());
    }
    let resp = http()
        .post("https://api.elevenlabs.io/v1/speech-to-text")
        .header("xi-api-key", s.elevenlabs_key.trim())
        .multipart(form)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let r: ElResp = check_status(resp).await?.json().await.map_err(|e| e.to_string())?;

    // Regroupe les mots en segments : changement de locuteur, pause > 1,5 s,
    // ou fin de phrase après 30 s.
    let mut out: Vec<RawSeg> = Vec::new();
    let mut cur: Option<RawSeg> = None;
    for w in r.words {
        if w.kind == "audio_event" {
            continue;
        }
        if w.kind == "spacing" {
            if let Some(c) = cur.as_mut() {
                c.text.push_str(&w.text);
            }
            continue;
        }
        let (start, end) = (w.start.unwrap_or(0.0), w.end.unwrap_or(0.0));
        let split = match &cur {
            None => true,
            Some(c) => {
                c.speaker != w.speaker_id
                    || start - c.end > 1.5
                    || (c.end - c.start > 30.0 && c.text.trim_end().ends_with(['.', '?', '!']))
            }
        };
        if split {
            if let Some(c) = cur.take() {
                out.push(c);
            }
            cur = Some(RawSeg {
                start,
                end,
                speaker: w.speaker_id.clone(),
                text: w.text,
                lang: r.language_code.clone(),
            });
        } else if let Some(c) = cur.as_mut() {
            c.text.push_str(&w.text);
            c.end = end;
        }
    }
    out.extend(cur);
    // ElevenLabs facture à la durée d'audio envoyée.
    Ok((out, pricing::by_duration(Engine::ElevenLabs, s, audio_seconds)))
}

// ---------------------------------------------------------------- OpenAI

#[derive(Deserialize)]
struct OaResp {
    #[serde(default)]
    segments: Vec<OaSeg>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    usage: Option<OpenAIUsage>,
}
#[derive(Deserialize)]
struct OaSeg {
    start: f64,
    end: f64,
    text: String,
    #[serde(default)]
    speaker: Option<String>,
}

/// Un appel à l'API de transcription OpenAI, avec nouvelles tentatives sur 429 / 5xx.
async fn openai_request(
    s: &Settings,
    model: &str,
    bytes: Vec<u8>,
    filename: &str,
    mime: &str,
    diarize_model: bool,
) -> Result<OaResp, String> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let part = reqwest::multipart::Part::bytes(bytes.clone()).file_name(filename.to_string()).mime_str(mime).unwrap();
        let mut form = reqwest::multipart::Form::new().text("model", model.to_string()).part("file", part);
        form = if diarize_model {
            form.text("response_format", "diarized_json").text("chunking_strategy", "auto")
        } else {
            form.text("response_format", "json")
        };
        let resp = http()
            .post("https://api.openai.com/v1/audio/transcriptions")
            .bearer_auth(s.openai_key.trim())
            .multipart(form)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        if (status.as_u16() == 429 || status.is_server_error()) && attempt < 4 {
            tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
            continue;
        }
        return check_status(resp).await?.json().await.map_err(|e| e.to_string());
    }
}

/// Morceaux envoyés en parallèle (modèles sans horodatage).
const PARALLEL: usize = 4;

pub async fn openai(
    s: &Settings,
    file: &Path,
    diarize: bool,
    audio_seconds: f64,
    progress: &(dyn Fn(f32, &str) + Send + Sync),
) -> Result<(Vec<RawSeg>, Cost), String> {
    if s.openai_key.trim().is_empty() {
        return Err(tr!("Clé API OpenAI manquante (Réglages).", "Missing OpenAI API key (Settings).", "Falta la clave API de OpenAI (Ajustes).", "OpenAI-API-Schlüssel fehlt (Einstellungen)."));
    }
    let model = if s.openai_model.trim().is_empty() { "gpt-4o-transcribe-diarize" } else { s.openai_model.trim() }.to_string();

    // Modèle de diarisation : un seul appel, la réponse contient segments + locuteurs + horodatages.
    if model.contains("diarize") {
        let bytes = read_file(file).await?;
        if bytes.len() > 25 * 1024 * 1024 {
            return Err(tr!("Fichier > 25 Mo : limite de l'API OpenAI. Utilisez un autre moteur pour les longs appels.", "File over 25 MB: OpenAI API limit. Use another engine for long calls.", "Archivo de más de 25 MB: límite de la API de OpenAI. Usa otro motor para llamadas largas.", "Datei über 25 MB: Limit der OpenAI-API. Für lange Anrufe eine andere Engine verwenden."));
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let r = openai_request(s, &model, bytes, &name, "audio/mpeg", true).await?;
        let cost = pricing::openai_cost(s, &r.usage.unwrap_or_default(), audio_seconds);
        let segs = r
            .segments
            .into_iter()
            .map(|g| RawSeg { start: g.start, end: g.end, speaker: if diarize { g.speaker } else { None }, text: g.text, lang: None })
            .collect();
        return Ok((segs, cost));
    }

    // Autres modèles (gpt-transcribe...) : texte seul, sans horodatage. On découpe la piste en
    // tours de parole et on transcrit chaque morceau pour conserver la chronologie.
    progress(0.0, &tr!("découpage aux silences", "splitting at silences", "dividiendo en los silencios", "Aufteilen an Pausen"));
    let path = file.to_path_buf();
    let chunks = tokio::task::spawn_blocking(move || super::chunks::make_chunks(&path))
        .await
        .map_err(|e| e.to_string())??;
    let total = chunks.len().max(1);
    let mut segs = Vec::new();
    let mut cost = Cost::default();
    let mut done = 0;
    for batch in chunks.chunks(PARALLEL) {
        let mut set = tokio::task::JoinSet::new();
        for c in batch {
            let (s2, model, wav, start, end) = (s.clone(), model.clone(), c.wav.clone(), c.start, c.end);
            set.spawn(async move { (start, end, openai_request(&s2, &model, wav, "chunk.wav", "audio/wav", false).await) });
        }
        while let Some(res) = set.join_next().await {
            let (start, end, r) = res.map_err(|e| e.to_string())?;
            let r = r?;
            cost.add(&pricing::openai_cost(s, &r.usage.unwrap_or_default(), end - start));
            let text = r.text.trim();
            if !text.is_empty() {
                segs.push(RawSeg { start, end, speaker: None, text: text.to_string(), lang: None });
            }
        }
        done += batch.len();
        progress(done as f32 / total as f32, &tr!("transcription ({done}/{total} morceaux)", "transcribing ({done}/{total} chunks)", "transcribiendo ({done}/{total} fragmentos)", "Transkription ({done}/{total} Teile)"));
    }
    segs.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    Ok((segs, cost))
}

// ---------------------------------------------------------------- liste des modèles

#[derive(Deserialize)]
struct OaModels {
    data: Vec<OaModel>,
}
#[derive(Deserialize)]
struct OaModel {
    id: String,
}

#[derive(Deserialize)]
struct DgModels {
    #[serde(default)]
    stt: Vec<DgModel>,
}
#[derive(Deserialize)]
struct DgModel {
    #[serde(default)]
    architecture: Option<String>,
    #[serde(default)]
    batch: Option<bool>,
}

/// Modèles de transcription disponibles pour le compte (fichiers, pas temps réel).
/// Vérifie la clé API auprès du fournisseur.
pub async fn verify_key(engine: Engine, s: &Settings) -> Result<String, String> {
    if engine == Engine::ElevenLabs {
        let key = s.elevenlabs_key.trim();
        if key.is_empty() {
            return Err(tr!("Clé API ElevenLabs manquante", "Missing ElevenLabs API key", "Falta la clave API de ElevenLabs", "ElevenLabs-API-Schlüssel fehlt"));
        }
        let resp = http().get("https://api.elevenlabs.io/v1/user").header("xi-api-key", key).send().await.map_err(|e| e.to_string())?;
        check_status(resp).await?;
    } else {
        list_models(engine, s).await?;
    }
    Ok(tr!("Clé API valide", "Valid API key", "Clave API válida", "API-Schlüssel gültig"))
}

pub async fn list_models(engine: Engine, s: &Settings) -> Result<Vec<String>, String> {
    let mut v: Vec<String> = match engine {
        Engine::OpenAI => {
            if s.openai_key.trim().is_empty() {
                return Err(tr!("Clé API OpenAI manquante", "Missing OpenAI API key", "Falta la clave API de OpenAI", "OpenAI-API-Schlüssel fehlt"));
            }
            let resp = http().get("https://api.openai.com/v1/models").bearer_auth(s.openai_key.trim()).send().await.map_err(|e| e.to_string())?;
            let r: OaModels = check_status(resp).await?.json().await.map_err(|e| e.to_string())?;
            r.data
                .into_iter()
                .map(|m| m.id)
                .filter(|id| (id.contains("transcribe") || id.starts_with("whisper")) && !id.contains("realtime") && !id.contains("live"))
                .collect()
        }
        Engine::Deepgram => {
            if s.deepgram_key.trim().is_empty() {
                return Err(tr!("Clé API Deepgram manquante", "Missing Deepgram API key", "Falta la clave API de Deepgram", "Deepgram-API-Schlüssel fehlt"));
            }
            let resp = http()
                .get("https://api.deepgram.com/v1/models")
                .header("Authorization", format!("Token {}", s.deepgram_key.trim()))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let r: DgModels = check_status(resp).await?.json().await.map_err(|e| e.to_string())?;
            r.stt
                .into_iter()
                .filter(|m| m.batch.unwrap_or(true))
                .filter_map(|m| m.architecture)
                .filter(|a| a.starts_with("nova"))
                .collect()
        }
        // Pas d'endpoint de liste pour la transcription chez ElevenLabs.
        Engine::ElevenLabs => vec!["scribe_v2".into(), "scribe_v1".into()],
        _ => vec![],
    };
    v.sort();
    v.dedup();
    v.reverse();
    Ok(v)
}
