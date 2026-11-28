use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Dossier où sont rangées les sessions (vide = Documents/Vocailo).
    pub recordings_dir: String,
    /// Nom affiché pour la piste micro dans les transcripts.
    pub user_name: String,
    /// Exécutables favoris, cochés par défaut (ex. "discord.exe").
    pub favorite_apps: Vec<String>,
    pub mic_enabled: bool,
    pub mic_device_id: Option<String>,
    /// Conserver les WAV bruts après l'encodage MP3.
    pub keep_wav: bool,
    pub mix_bitrate: u32,
    /// Passer automatiquement en mode PIP au démarrage d'un enregistrement.
    pub pip_on_record: bool,
    /// Petits sons au démarrage et à l'arrêt d'un enregistrement.
    pub sounds: bool,

    /// Modèle Whisper local : « auto » (choisi selon le matériel) ou un identifiant du catalogue.
    pub local_model: String,
    /// Utiliser le GPU quand il est disponible.
    pub local_use_gpu: bool,
    pub remote_url: String,
    pub remote_token: String,
    pub min_speakers: Option<u32>,
    pub max_speakers: Option<u32>,

    pub deepgram_key: String,
    pub deepgram_model: String,
    pub elevenlabs_key: String,
    pub elevenlabs_model: String,
    pub openai_key: String,
    pub openai_model: String,
    /// Surcharges de prix ($/min d'audio) ; None = tarif par défaut.
    pub deepgram_price: Option<f64>,
    pub elevenlabs_price: Option<f64>,
    pub openai_price: Option<f64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recordings_dir: String::new(),
            user_name: "Moi".into(),
            favorite_apps: vec!["discord.exe".into()],
            mic_enabled: true,
            mic_device_id: None,
            keep_wav: false,
            mix_bitrate: 128,
            pip_on_record: false,
            sounds: true,
            local_model: "auto".into(),
            local_use_gpu: true,
            remote_url: String::new(),
            remote_token: String::new(),
            min_speakers: None,
            max_speakers: None,
            deepgram_key: String::new(),
            deepgram_model: "nova-3".into(),
            elevenlabs_key: String::new(),
            elevenlabs_model: "scribe_v2".into(),
            openai_key: String::new(),
            openai_model: "gpt-4o-transcribe-diarize".into(),
            deepgram_price: None,
            elevenlabs_price: None,
            openai_price: None,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn recordings_path(&self, fallback: &Path) -> PathBuf {
        if self.recordings_dir.trim().is_empty() {
            fallback.to_path_buf()
        } else {
            PathBuf::from(self.recordings_dir.trim())
        }
    }
}
