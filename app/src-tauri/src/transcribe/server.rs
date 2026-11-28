//! Client du service de transcription auto-hébergé (dossier `transcriber/`), pour déporter
//! la transcription sur un serveur (ex. GPU AMD sous Linux).
//!
//! API :
//!   GET  /v1/health                     -> { ok, device, model, diarization }
//!   POST /v1/jobs (multipart)           -> { id }
//!   GET  /v1/jobs/{id}                  -> { status, progress, stage, result?, error? }

use super::{check_status, http, read_file, RawSeg};
use crate::settings::Settings;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

fn url(base: &str, path: &str) -> String {
    format!("{}{}", base.trim().trim_end_matches('/'), path)
}

fn auth(req: reqwest::RequestBuilder, token: &str) -> reqwest::RequestBuilder {
    if token.trim().is_empty() {
        req
    } else {
        req.bearer_auth(token.trim())
    }
}

#[derive(Deserialize)]
struct Health {
    #[serde(default)]
    device: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    diarization: bool,
}

pub async fn health(base: &str, token: &str) -> Result<String, String> {
    if base.trim().is_empty() {
        return Err("URL non configurée".into());
    }
    let resp = auth(http().get(url(base, "/v1/health")), token)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| format!("Service injoignable : {e}"))?;
    let h: Health = check_status(resp).await?.json().await.map_err(|e| e.to_string())?;
    Ok(format!(
        "OK — {} sur {}{}",
        h.model,
        h.device,
        if h.diarization { ", diarisation active" } else { ", diarisation indisponible" }
    ))
}

#[derive(Deserialize)]
struct JobCreated {
    id: String,
}

#[derive(Deserialize)]
struct JobResult {
    segments: Vec<RawSeg>,
}

#[derive(Deserialize)]
struct Job {
    status: String,
    #[serde(default)]
    progress: f32,
    #[serde(default)]
    stage: String,
    #[serde(default)]
    result: Option<JobResult>,
    #[serde(default)]
    error: Option<String>,
}

pub async fn transcribe(
    base: &str,
    token: &str,
    file: &Path,
    diarize: bool,
    s: &Settings,
    progress: &(dyn Fn(f32, &str) + Send + Sync),
) -> Result<Vec<RawSeg>, String> {
    let bytes = read_file(file).await?;
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let part = reqwest::multipart::Part::bytes(bytes).file_name(name).mime_str("audio/mpeg").unwrap();
    let mut form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("diarize", diarize.to_string());
    if let Some(n) = s.min_speakers {
        form = form.text("min_speakers", n.to_string());
    }
    if let Some(n) = s.max_speakers {
        form = form.text("max_speakers", n.to_string());
    }
    let resp = auth(http().post(url(base, "/v1/jobs")), token)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Envoi impossible : {e}"))?;
    let job: JobCreated = check_status(resp).await?.json().await.map_err(|e| e.to_string())?;

    let mut failures = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let resp = auth(http().get(url(base, &format!("/v1/jobs/{}", job.id))), token)
            .timeout(Duration::from_secs(20))
            .send()
            .await;
        let resp = match resp {
            Ok(r) => r,
            Err(e) => {
                failures += 1;
                if failures > 15 {
                    return Err(format!("Service injoignable : {e}"));
                }
                continue;
            }
        };
        failures = 0;
        let j: Job = check_status(resp).await?.json().await.map_err(|e| e.to_string())?;
        match j.status.as_str() {
            "done" => return Ok(j.result.map(|r| r.segments).unwrap_or_default()),
            "error" => return Err(j.error.unwrap_or_else(|| "Erreur inconnue côté service".into())),
            _ => progress(j.progress.clamp(0.0, 0.99), if j.stage.is_empty() { &j.status } else { &j.stage }),
        }
    }
}
