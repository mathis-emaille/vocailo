use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Empty: Documents/Vocailo.
    pub recordings_dir: String,
    /// Shown for the mic track in transcripts.
    pub user_name: String,
    /// Exe names checked by default, e.g. "discord.exe".
    pub favorite_apps: Vec<String>,
    pub mic_enabled: bool,
    pub mic_device_id: Option<String>,
    pub keep_wav: bool,
    pub mix_bitrate: u32,
    pub pip_on_record: bool,
    pub sounds: bool,
    /// dark, light, blur-dark, blur-light.
    pub theme: String,
    /// fr, en, es, de. Empty: system language, resolved by the UI on first launch.
    pub language: String,
    /// Language of the prompts sent to Claude. Empty: same as `language`.
    pub ai_language: String,

    pub dictation_enabled: bool,
    /// Listens while held, pastes on release.
    pub dictation_hold: String,
    /// First press starts, the next one transcribes and pastes.
    pub dictation_toggle: String,
    /// When false the shortcut string is kept, just inactive.
    pub dictation_hold_on: bool,
    pub dictation_toggle_on: bool,
    /// Minutes, 0 = forever.
    pub dictation_retention_min: u32,
    pub dictation_restore_clipboard: bool,
    /// Lower the PC volume while listening.
    pub dictation_duck: bool,
    /// Percent of the volume kept while ducked.
    pub dictation_duck_level: u32,
    /// Shortcut pressed when listening starts and again when it ends (a voice app's mute toggle).
    /// Empty: off.
    pub dictation_mute_keys: String,
    /// Exe of the voice app: the shortcut is only pressed while it uses a mic (in a call).
    /// Empty: always pressed.
    pub dictation_mute_app: String,
    /// Empty: the recording mic. "default": the system default. Otherwise a device id.
    pub dictation_mic: String,
    /// local, remote, deepgram, elevenlabs, openai.
    pub dictation_engine: String,
    /// Empty: same model as recordings.
    pub dictation_local_model: String,

    /// "auto" (picked from the hardware) or a catalog id.
    pub local_model: String,
    pub local_use_gpu: bool,
    pub remote_url: String,
    pub remote_token: String,

    pub deepgram_key: String,
    pub deepgram_model: String,
    pub elevenlabs_key: String,
    pub elevenlabs_model: String,
    pub openai_key: String,
    pub openai_model: String,
    /// $/min of audio. None: default rate.
    pub deepgram_price: Option<f64>,
    pub elevenlabs_price: Option<f64>,
    pub openai_price: Option<f64>,

    pub autostart: bool,
    pub telemetry: bool,
    /// Off by default: gives Claude Desktop access to every transcript.
    pub claude_desktop_access: bool,
    /// Generated on first launch, never changed by the UI.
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
            ai_language: String::new(),
            dictation_enabled: true,
            dictation_hold: "Ctrl+Shift+Space".into(),
            dictation_toggle: "Ctrl+Alt+Space".into(),
            dictation_hold_on: true,
            dictation_toggle_on: true,
            dictation_retention_min: 3 * 24 * 60,
            dictation_restore_clipboard: true,
            dictation_duck: true,
            dictation_duck_level: 20,
            dictation_mute_keys: String::new(),
            dictation_mute_app: String::new(),
            dictation_mic: String::new(),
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
    pub fn ai_lang(&self) -> crate::l10n::Lang {
        crate::l10n::Lang::parse(if self.ai_language.trim().is_empty() { &self.language } else { &self.ai_language })
    }

    /// Encrypted on disk.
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

/// Windows: DPAPI, bound to the Windows account, stored as `dpapi:<hex>`. Elsewhere: plain text
/// (no keychain yet). Values without the prefix are read as is, which migrates old settings on
/// the next save.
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
