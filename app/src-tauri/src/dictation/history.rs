//! Historique des dictées. Une entrée = un dossier :
//!
//! ```text
//! <données de l'app>/dictation/2026-11-28_14-03-12-481/
//!   entry.json      métadonnées et texte
//!   part-000.wav    audio en tranches de 5 s (mono 16 bits 16 kHz)
//!   part-001.wav
//! ```
//!
//! Les tranches sont écrites pendant la dictée : après un plantage, l'entrée reste en statut
//! `recording` ou `transcribing` et peut être transcrite plus tard.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const ENTRY_FILE: &str = "entry.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Recording,
    Transcribing,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub created_at: String,
    pub duration_s: f64,
    pub status: Status,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub error: Option<String>,
    /// "hold" ou "toggle".
    pub mode: String,
    /// Calculé à la lecture : dictée coupée par un plantage, audio récupérable.
    #[serde(default, skip_deserializing)]
    pub interrupted: bool,
}

impl Entry {
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("{ENTRY_FILE}.tmp"));
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, dir.join(ENTRY_FILE)).map_err(|e| e.to_string())
    }

    pub fn load(dir: &Path) -> Result<Self, String> {
        let raw = std::fs::read(dir.join(ENTRY_FILE)).map_err(|e| e.to_string())?;
        serde_json::from_slice(&raw).map_err(|e| e.to_string())
    }
}

/// Dossier d'une entrée, en refusant tout identifiant qui sortirait de la racine.
pub fn dir_of(root: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains(['/', '\\', '.']) {
        return Err(tr!("Dictée introuvable", "Dictation not found", "Dictado no encontrado", "Diktat nicht gefunden"));
    }
    let d = root.join(id);
    if d.join(ENTRY_FILE).is_file() {
        Ok(d)
    } else {
        Err(tr!("Dictée introuvable", "Dictation not found", "Dictado no encontrado", "Diktat nicht gefunden"))
    }
}

/// Toutes les entrées, la plus récente d'abord. `current` : dictée en cours, jamais « interrompue ».
pub fn list(root: &Path, current: &[String]) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(root) else { return vec![] };
    let mut out: Vec<Entry> = rd
        .flatten()
        .filter_map(|e| Entry::load(&e.path()).ok())
        .map(|mut e| {
            e.interrupted = matches!(e.status, Status::Recording | Status::Transcribing) && !current.contains(&e.id);
            e
        })
        .collect();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

/// Tranches audio d'une entrée, dans l'ordre.
pub fn parts(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("part-") && n.ends_with(".wav")))
        .collect();
    v.sort();
    v
}

/// Relit l'audio de toutes les tranches (mono f32 16 kHz). Tolère une tranche dont l'en-tête
/// n'a pas été finalisé (plantage) : les données sont lues jusqu'à la fin du fichier.
pub fn read_audio(dir: &Path) -> Vec<f32> {
    let mut out = Vec::new();
    for p in parts(dir) {
        let Ok(raw) = std::fs::read(&p) else { continue };
        let Some(start) = data_offset(&raw) else { continue };
        out.extend(raw[start..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0));
    }
    out
}

/// Début des données PCM d'un WAV (après le bloc `data`).
fn data_offset(raw: &[u8]) -> Option<usize> {
    if raw.len() < 12 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
        return None;
    }
    let mut i = 12;
    while i + 8 <= raw.len() {
        let id = &raw[i..i + 4];
        let len = u32::from_le_bytes([raw[i + 4], raw[i + 5], raw[i + 6], raw[i + 7]]) as usize;
        if id == b"data" {
            return Some(i + 8);
        }
        i += 8 + len + (len & 1);
    }
    None
}

/// Supprime les entrées plus vieilles que `retention_min` minutes (0 = jamais). Renvoie le nombre
/// d'entrées supprimées. `keep` : entrées en cours, jamais supprimées.
pub fn purge(root: &Path, retention_min: u32, keep: &[String]) -> usize {
    if retention_min == 0 {
        return 0;
    }
    let limit = chrono::Local::now() - chrono::Duration::minutes(retention_min as i64);
    let mut n = 0;
    for e in list(root, keep) {
        if keep.contains(&e.id) {
            continue;
        }
        let old = chrono::DateTime::parse_from_rfc3339(&e.created_at).map(|d| d < limit).unwrap_or(false);
        if old && std::fs::remove_dir_all(root.join(&e.id)).is_ok() {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_unfinalized_wav() {
        let dir = std::env::temp_dir().join(format!("vocailo-dict-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let spec = hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(dir.join("part-000.wav"), spec).unwrap();
        for _ in 0..1600 {
            w.write_sample(16384i16).unwrap();
        }
        w.finalize().unwrap();
        // Deuxième tranche jamais finalisée : en-tête à zéro, données quand même présentes.
        let mut w = hound::WavWriter::create(dir.join("part-001.wav"), spec).unwrap();
        for _ in 0..800 {
            w.write_sample(-16384i16).unwrap();
        }
        w.flush().unwrap();
        std::mem::forget(w);
        let a = read_audio(&dir);
        assert!(a.len() >= 2400);
        assert!((a[0] - 0.5).abs() < 1e-3 && (a[2000] + 0.5).abs() < 1e-3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_escaping_ids() {
        let root = std::env::temp_dir();
        assert!(dir_of(&root, "../x").is_err());
        assert!(dir_of(&root, "").is_err());
    }
}
