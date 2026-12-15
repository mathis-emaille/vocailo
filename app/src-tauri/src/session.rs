//! Session folder layout:
//!
//! ```text
//! 2026-11-27_20-46-54/
//!   transcript.md
//!   mix.mp3              all tracks mixed
//!   discord/discord.mp3  one folder per source
//!   micro/micro.mp3
//!   .vocailo/            internal: session.json, transcript.json, caches
//! ```
//!
//! Old sessions keep everything at the root: internal files are looked up there as a fallback
//! and moved into `.vocailo/` on the next write.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const META_FILE: &str = "session.json";
pub const SYS_DIR: &str = ".vocailo";

pub fn sys_dir(dir: &Path) -> Result<PathBuf, String> {
    let d = dir.join(SYS_DIR);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

pub fn find_sys_file(dir: &Path, name: &str) -> Option<PathBuf> {
    [dir.join(SYS_DIR).join(name), dir.join(name)].into_iter().find(|p| p.exists())
}

pub fn write_sys_file(dir: &Path, name: &str, data: &[u8]) -> Result<(), String> {
    let sys = sys_dir(dir)?;
    let tmp = sys.join(format!("{name}.tmp"));
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, sys.join(name)).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(dir.join(name));
    Ok(())
}

fn is_session(dir: &Path) -> bool {
    find_sys_file(dir, META_FILE).is_some()
}

/// `None` if nothing usable is left (empty, Windows reserved name...).
pub fn slug(label: &str) -> Option<String> {
    let mut out = String::new();
    for c in label.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(24);
    let out = out.trim_matches('-').to_string();
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
    let reserved = RESERVED.contains(&out.as_str())
        || ((out.starts_with("com") || out.starts_with("lpt")) && out.len() == 4 && out.as_bytes()[3].is_ascii_digit());
    (!out.is_empty() && !reserved).then_some(out)
}

pub fn source_dirs<'a>(labels: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut used: Vec<String> = Vec::new();
    for (i, label) in labels.into_iter().enumerate() {
        let base = slug(label).unwrap_or_else(|| format!("source{}", i + 1));
        let mut name = base.clone();
        let mut n = 2;
        while used.contains(&name) || name == SYS_DIR {
            name = format!("{base}-{n}");
            n += 1;
        }
        used.push(name);
    }
    used
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Also left by a crash when no capture is active.
    Recording,
    Finalizing,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackMeta {
    pub id: String,
    /// mic | app | system
    pub kind: String,
    pub label: String,
    /// App tracks only, for the UI icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    pub wav: String,
    #[serde(default)]
    pub mp3: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    /// Capture problems met while recording (silent stream, lost output...), timestamped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptInfo {
    pub engine: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMeta {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub status: Status,
    #[serde(default)]
    pub duration_s: f64,
    pub tracks: Vec<TrackMeta>,
    #[serde(default)]
    pub mix: Option<String>,
    #[serde(default)]
    pub transcript: Option<TranscriptInfo>,
    #[serde(default)]
    pub error: Option<String>,
    /// Absolute, set on load.
    #[serde(skip_deserializing, default)]
    pub dir: String,
    /// Interrupted by a crash, to recover.
    #[serde(skip_deserializing, default)]
    pub interrupted: bool,
}

impl SessionMeta {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let path = find_sys_file(dir, META_FILE).ok_or("Session introuvable")?;
        let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut m: SessionMeta = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        m.dir = dir.to_string_lossy().into_owned();
        Ok(m)
    }

    /// Atomic, to survive a crash.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_sys_file(dir, META_FILE, json.as_bytes())
    }
}

pub fn list(root: &Path) -> Vec<SessionMeta> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for e in entries.flatten() {
            let p = e.path();
            if is_session(&p) {
                if let Ok(m) = SessionMeta::load(&p) {
                    out.push(m);
                }
            }
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

pub fn dir_of(root: &Path, id: &str) -> Result<PathBuf, String> {
    // The id is a folder name: reject anything that could escape the root.
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        return Err(tr!("Identifiant de session invalide", "Invalid session ID", "Identificador de sesión no válido", "Ungültige Sitzungs-ID"));
    }
    let d = root.join(id);
    if !is_session(&d) {
        return Err(tr!("Session introuvable", "Session not found", "Sesión no encontrada", "Sitzung nicht gefunden"));
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_safe() {
        assert_eq!(slug("Micro (Mathis)").as_deref(), Some("micro-mathis"));
        assert_eq!(slug("Élève Été").as_deref(), Some("eleve-ete"));
        assert_eq!(slug("  ### ").as_deref(), None);
        assert_eq!(slug("CON").as_deref(), None);
        assert_eq!(slug("COM1").as_deref(), None);
        assert!(slug("un nom vraiment beaucoup trop long pour un dossier").unwrap().len() <= 24);
    }

    #[test]
    fn source_dirs_are_unique() {
        let d = source_dirs(["Discord", "Discord", "日本語", ".vocailo"]);
        assert_eq!(d, ["discord", "discord-2", "source3", "vocailo"]);
    }
}
