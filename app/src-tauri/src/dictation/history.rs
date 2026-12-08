//! One folder per dictation:
//!
//! ```text
//! <app_data>/dictation/2026-11-28_14-03-12-481/
//!   entry.json      metadata and text
//!   part-000.wav    5 s audio slices (mono 16-bit 16 kHz)
//!   part-001.wav
//! ```
//!
//! Slices are written during the dictation: after a crash the entry stays `recording` or
//! `transcribing` and can be transcribed later.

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
    /// "hold" or "toggle".
    pub mode: String,
    /// Cut by a crash, audio recoverable. Computed on list.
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

/// Rejects any id that would escape the root.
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

/// Newest first. `current`: dictations in progress, never marked interrupted.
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

/// Mono f32 16 kHz. Tolerates a slice whose header was never finalized (crash): data is read
/// to the end of the file.
pub fn read_audio(dir: &Path) -> Vec<f32> {
    let mut out = Vec::new();
    for p in parts(dir) {
        let Ok(raw) = std::fs::read(&p) else { continue };
        let Some(start) = data_offset(&raw) else { continue };
        out.extend(raw[start..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0));
    }
    out
}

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

/// `retention_min` 0 = never. Returns the number removed. `keep`: in progress, never removed.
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
        // Second slice never finalized: header at zero, data still there.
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
