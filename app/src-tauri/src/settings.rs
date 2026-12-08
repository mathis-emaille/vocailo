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
    /// Thème de l'interface : dark, light, blur-dark, blur-light.
    pub theme: String,
    /// Langue de l'interface et des fichiers produits (fr, en, es, de). Vide = langue du système,
    /// résolue par l'interface au premier lancement.
    pub language: String,

    /// Dictée : raccourcis globaux actifs.
    pub dictation_enabled: bool,
    /// Raccourci à maintenir : écoute tant qu'il est enfoncé, colle au relâchement.
    pub dictation_hold: String,
    /// Raccourci bascule : un appui démarre, le suivant transcrit et colle.
    pub dictation_toggle: String,
    /// Raccourci à maintenir actif (garde la combinaison même désactivé).
    pub dictation_hold_on: bool,
    /// Raccourci bascule actif.
    pub dictation_toggle_on: bool,
    /// Durée de conservation de l'historique de dictée, en minutes (0 = toujours).
    pub dictation_retention_min: u32,
    /// Remettre le contenu précédent du presse-papiers après le collage.
    pub dictation_restore_clipboard: bool,
    /// Baisser le volume du PC pendant l'écoute.
    pub dictation_duck: bool,
    /// Moteur de transcription de la dictée (local, remote, deepgram, elevenlabs, openai).
    pub dictation_engine: String,
    /// Modèle Whisper local propre à la dictée (vide = celui des appels).
    pub dictation_local_model: String,

    /// Modèle Whisper local : « auto » (choisi selon le matériel) ou un identifiant du catalogue.
    pub local_model: String,
    /// Utiliser le GPU quand il est disponible.
    pub local_use_gpu: bool,
    pub remote_url: String,
    pub remote_token: String,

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

    /// Lancer l'app à l'ouverture de session Windows (voir `autostart.rs`). Activé par défaut.
    pub autostart: bool,
    /// Statistiques d'usage (voir `telemetry.rs`). Activé par défaut, désactivable.
    pub telemetry: bool,
    /// Vocailo's MCP server declared in Claude Desktop (`claude/desktop.rs`). Off by default:
    /// it gives Claude Desktop access to every transcript.
    pub claude_desktop_access: bool,
    /// Identifiant aléatoire de l'installation, généré au premier lancement. Jamais modifié par l'UI.
    pub install_id: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recordings_dir: String::new(),
            user_name: String::new(),
            favorite_apps: Vec::new(),
            mic_enabled: true,
            mic_device_id: None,
            keep_wav: false,
            mix_bitrate: 128,
            pip_on_record: false,
            sounds: true,
            theme: "dark".into(),
            language: String::new(),
            dictation_enabled: true,
            dictation_hold: "Ctrl+Shift+Space".into(),
            dictation_toggle: "Ctrl+Alt+Space".into(),
            dictation_hold_on: true,
            dictation_toggle_on: true,
            dictation_retention_min: 3 * 24 * 60,
            dictation_restore_clipboard: true,
            dictation_duck: true,
            dictation_engine: "local".into(),
            dictation_local_model: String::new(),
            local_model: "auto".into(),
            local_use_gpu: true,
            remote_url: String::new(),
            remote_token: String::new(),
            deepgram_key: String::new(),
            deepgram_model: "nova-3".into(),
            elevenlabs_key: String::new(),
            elevenlabs_model: "scribe_v2".into(),
            openai_key: String::new(),
            openai_model: "gpt-4o-transcribe-diarize".into(),
            deepgram_price: None,
            elevenlabs_price: None,
            openai_price: None,
            autostart: true,
            telemetry: true,
            claude_desktop_access: false,
            install_id: String::new(),
        }
    }
}

impl Settings {
    /// Champs secrets, chiffrés sur disque.
    fn secrets_mut(&mut self) -> [&mut String; 4] {
        [&mut self.remote_token, &mut self.deepgram_key, &mut self.elevenlabs_key, &mut self.openai_key]
    }

    pub fn load(path: &Path) -> Self {
        let mut s: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        for v in s.secrets_mut() {
            *v = secret::reveal(v);
        }
        if s.install_id.is_empty() {
            s.install_id = crate::telemetry::new_install_id();
            let _ = s.save(path);
        }
        s
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut disk = self.clone();
        for v in disk.secrets_mut() {
            *v = secret::protect(v);
        }
        let json = serde_json::to_string_pretty(&disk).map_err(|e| e.to_string())?;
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

/// Chiffrement des clés API sur disque.
///
/// Windows : DPAPI (`CryptProtectData`), lié au compte utilisateur Windows. Le fichier copié
/// sur une autre machine ou un autre compte ne révèle rien. Valeur stockée : `dpapi:<hex>`.
/// Ailleurs : stockage en clair (pas encore de trousseau). Une valeur sans préfixe est lue
/// telle quelle, ce qui migre les anciens réglages au prochain enregistrement.
mod secret {
    const PREFIX: &str = "dpapi:";

    pub fn protect(plain: &str) -> String {
        if plain.is_empty() {
            return String::new();
        }
        match imp::encrypt(plain.as_bytes()) {
            Some(bytes) => format!("{PREFIX}{}", to_hex(&bytes)),
            None => plain.to_string(),
        }
    }

    pub fn reveal(stored: &str) -> String {
        let Some(hex) = stored.strip_prefix(PREFIX) else {
            return stored.to_string();
        };
        from_hex(hex)
            .and_then(|b| imp::decrypt(&b))
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default()
    }

    fn to_hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    fn from_hex(s: &str) -> Option<Vec<u8>> {
        if s.len() % 2 != 0 {
            return None;
        }
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
    }

    #[cfg(windows)]
    mod imp {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };

        fn run(input: &[u8], encrypt: bool) -> Option<Vec<u8>> {
            let blob_in = CRYPT_INTEGER_BLOB { cbData: input.len() as u32, pbData: input.as_ptr() as *mut u8 };
            let mut out = CRYPT_INTEGER_BLOB::default();
            unsafe {
                let r = if encrypt {
                    CryptProtectData(&blob_in, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
                } else {
                    CryptUnprotectData(&blob_in, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
                };
                r.ok()?;
                let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
                let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
                Some(v)
            }
        }

        pub fn encrypt(b: &[u8]) -> Option<Vec<u8>> {
            run(b, true)
        }
        pub fn decrypt(b: &[u8]) -> Option<Vec<u8>> {
            run(b, false)
        }
    }

    #[cfg(not(windows))]
    mod imp {
        pub fn encrypt(_: &[u8]) -> Option<Vec<u8>> {
            None
        }
        pub fn decrypt(_: &[u8]) -> Option<Vec<u8>> {
            None
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn roundtrip() {
            let stored = protect("sk-test-123");
            assert_eq!(reveal(&stored), "sk-test-123");
            if cfg!(windows) {
                assert!(stored.starts_with(PREFIX) && !stored.contains("sk-test"));
            }
            assert_eq!(reveal("ancienne-cle-en-clair"), "ancienne-cle-en-clair");
            assert_eq!(protect(""), "");
        }
    }
}
