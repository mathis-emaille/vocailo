//! Métadonnées d'une session d'enregistrement (`session.json` dans son dossier).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const META_FILE: &str = "session.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// En cours d'enregistrement (ou interrompue par un crash si aucune capture n'est active).
    Recording,
    /// Encodage MP3 en cours.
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
    /// Exécutable d'une piste d'application (icône dans l'interface).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    pub wav: String,
    #[serde(default)]
    pub mp3: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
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
    /// Chemin absolu du dossier (calculé au chargement, non stocké).
    #[serde(skip_deserializing, default)]
    pub dir: String,
    /// Session interrompue (crash) à récupérer : calculé, non stocké.
    #[serde(skip_deserializing, default)]
    pub interrupted: bool,
}

impl SessionMeta {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let s = std::fs::read_to_string(dir.join(META_FILE)).map_err(|e| e.to_string())?;
        let mut m: SessionMeta = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        m.dir = dir.to_string_lossy().into_owned();
        Ok(m)
    }

    /// Écriture atomique (fichier temporaire puis renommage) pour survivre à un crash.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("{META_FILE}.tmp"));
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, dir.join(META_FILE)).map_err(|e| e.to_string())
    }
}

pub fn list(root: &Path) -> Vec<SessionMeta> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for e in entries.flatten() {
            let p = e.path();
            if p.join(META_FILE).exists() {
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
    // L'id est un nom de dossier : on refuse tout ce qui pourrait sortir du dossier racine.
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        return Err("Identifiant de session invalide".into());
    }
    let d = root.join(id);
    if !d.join(META_FILE).exists() {
        return Err("Session introuvable".into());
    }
    Ok(d)
}
