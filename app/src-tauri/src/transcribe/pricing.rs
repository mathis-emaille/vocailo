//! Tarifs des API cloud (USD), relevés en novembre 2026 — à vérifier sur les pages officielles :
//!   OpenAI     https://openai.com/api/pricing
//!   Deepgram   https://deepgram.com/pricing
//!   ElevenLabs https://elevenlabs.io/pricing/api
//! Chaque tarif peut être remplacé dans les Réglages (prix $/min).

use super::Engine;
use crate::settings::Settings;
use serde::{Deserialize, Serialize};

/// Prix par minute d'audio pour un modèle donné (tarif par défaut).
fn default_rate(engine: Engine, model: &str) -> Option<f64> {
    let m = model.to_lowercase();
    match engine {
        Engine::OpenAI => Some(match m.as_str() {
            x if x.starts_with("gpt-4o-mini-transcribe") => 0.003,
            x if x.starts_with("gpt-4o-transcribe") => 0.006, // y compris -diarize
            x if x.starts_with("gpt-transcribe") => 0.0045,
            x if x.starts_with("whisper") => 0.006,
            _ => return None,
        }),
        // Pré-enregistré, Nova-3 multilingue (language=multi), diarisation incluse.
        Engine::Deepgram => Some(if m.starts_with("nova-3") { 0.0052 } else { 0.0043 }),
        // Scribe : 0,22 $/heure d'audio.
        Engine::ElevenLabs => Some(0.22 / 60.0),
        Engine::Local | Engine::Remote => Some(0.0),
    }
}

pub fn model_for(engine: Engine, s: &Settings) -> String {
    match engine {
        Engine::OpenAI => s.openai_model.clone(),
        Engine::Deepgram => s.deepgram_model.clone(),
        Engine::ElevenLabs => s.elevenlabs_model.clone(),
        Engine::Local | Engine::Remote => String::new(),
    }
}

/// Prix par minute effectif (surcharge des Réglages sinon tarif par défaut).
pub fn rate_per_min(engine: Engine, s: &Settings) -> Option<f64> {
    let over = match engine {
        Engine::OpenAI => s.openai_price,
        Engine::Deepgram => s.deepgram_price,
        Engine::ElevenLabs => s.elevenlabs_price,
        _ => None,
    };
    over.or_else(|| default_rate(engine, &model_for(engine, s)))
}

/// Tarifs au token d'OpenAI (USD / million) : (entrée audio, entrée texte, sortie).
fn openai_token_prices(model: &str) -> Option<(f64, f64, f64)> {
    let m = model.to_lowercase();
    if m.starts_with("gpt-4o-mini-transcribe") {
        Some((3.0, 1.25, 5.0))
    } else if m.starts_with("gpt-4o-transcribe") {
        Some((6.0, 2.5, 10.0))
    } else {
        None
    }
}

/// Usage renvoyé par OpenAI dans la réponse de transcription.
#[derive(Debug, Deserialize, Default)]
pub struct OpenAIUsage {
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default)]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub input_token_details: Option<TokenDetails>,
}

#[derive(Debug, Deserialize, Default)]
pub struct TokenDetails {
    #[serde(default)]
    pub audio_tokens: Option<u64>,
    #[serde(default)]
    pub text_tokens: Option<u64>,
}

/// Coût facturé pour un appel (une piste).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Cost {
    pub usd: f64,
    pub billed_minutes: f64,
    /// Comment le coût a été calculé (affiché dans l'appli).
    pub basis: String,
}

impl Cost {
    pub fn add(&mut self, other: &Cost) {
        self.usd += other.usd;
        self.billed_minutes += other.billed_minutes;
        if self.basis.is_empty() {
            self.basis = other.basis.clone();
        } else if !self.basis.contains(&other.basis) {
            self.basis = format!("{} + {}", self.basis, other.basis);
        }
    }
}

/// Coût à partir de la durée facturée renvoyée par le fournisseur.
pub fn by_duration(engine: Engine, s: &Settings, seconds: f64) -> Cost {
    let rate = rate_per_min(engine, s).unwrap_or(0.0);
    Cost {
        usd: seconds / 60.0 * rate,
        billed_minutes: seconds / 60.0,
        basis: "durée facturée".into(),
    }
}

/// Coût OpenAI : à partir des tokens si le tarif au token est connu, sinon de la durée.
pub fn openai_cost(s: &Settings, usage: &OpenAIUsage, audio_seconds: f64) -> Cost {
    if let Some(sec) = usage.seconds.filter(|_| usage.kind == "duration") {
        return by_duration(Engine::OpenAI, s, sec);
    }
    if let (Some((p_audio, p_text, p_out)), Some(inp), Some(out)) =
        (openai_token_prices(&s.openai_model), usage.input_tokens, usage.output_tokens)
    {
        if s.openai_price.is_none() {
            let (audio, text) = match &usage.input_token_details {
                Some(d) => (d.audio_tokens.unwrap_or(inp), d.text_tokens.unwrap_or(0)),
                None => (inp, 0),
            };
            let usd = (audio as f64 * p_audio + text as f64 * p_text + out as f64 * p_out) / 1e6;
            return Cost { usd, billed_minutes: audio_seconds / 60.0, basis: "tokens facturés".into() };
        }
    }
    by_duration(Engine::OpenAI, s, audio_seconds)
}

#[derive(Serialize)]
pub struct Estimate {
    pub usd: f64,
    pub rate_per_min: f64,
    pub minutes: f64,
    pub tracks: usize,
    pub model: String,
}

pub fn estimate(engine: Engine, s: &Settings, track_minutes: &[f64]) -> Option<Estimate> {
    let rate = rate_per_min(engine, s)?;
    let minutes: f64 = track_minutes.iter().sum();
    Some(Estimate {
        usd: minutes * rate,
        rate_per_min: rate,
        minutes,
        tracks: track_minutes.len(),
        model: model_for(engine, s),
    })
}
