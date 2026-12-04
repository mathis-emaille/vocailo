//! Capture audio multiplateforme.
//!
//! Chaque backend d'OS expose :
//! - `list_apps()` : applications qui ont une session audio (pour la capture par application)
//! - `list_input_devices()` : micros disponibles
//! - `capture_loop()` : boucle bloquante qui livre de l'audio mono f32 @ 48 kHz
//!
//! Windows : WASAPI (process loopback). Linux : PulseAudio / PipeWire via `pactl` et `parec`.
//! macOS : Core Audio + Core Audio Process Taps (macOS 14.2+).

use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::time::Instant;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{capture_loop, exe_path, list_apps, list_input_devices};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use self::macos::{capture_loop, exe_path, list_apps, list_input_devices};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::{capture_loop, list_apps, list_input_devices};

/// Pas d'extraction d'icône hors Windows et macOS pour l'instant.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn exe_path(_exe: &str) -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod unsupported;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use self::unsupported::{capture_loop, list_apps, list_input_devices};

/// Fréquence d'échantillonnage interne de toutes les pistes.
pub const SAMPLE_RATE: u32 = 48_000;

#[derive(Debug, Clone, Serialize)]
pub struct AudioApp {
    /// Nom d'exécutable en minuscules (clé stable, ex. "discord.exe").
    pub exe: String,
    /// Nom lisible (ex. "Discord").
    pub name: String,
    /// Une session audio de l'app est actuellement active (son en cours).
    pub active: bool,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceSpec {
    Mic { device_id: Option<String> },
    App { exe: String, name: String },
    System,
}

impl SourceSpec {
    pub fn label(&self, user_name: &str) -> String {
        match self {
            SourceSpec::Mic { .. } => {
                let n = crate::l10n::user_name(user_name);
                tr!("Micro ({n})", "Mic ({n})", "Micrófono ({n})", "Mikrofon ({n})")
            },
            SourceSpec::App { name, .. } => name.clone(),
            SourceSpec::System => tr!("Son du système", "System audio", "Audio del sistema", "Systemton"),
        }
    }
    /// Exécutable capturé (piste d'application), pour retrouver son icône.
    pub fn exe(&self) -> Option<String> {
        match self {
            SourceSpec::App { exe, .. } => Some(exe.clone()),
            _ => None,
        }
    }
    pub fn kind(&self) -> &'static str {
        match self {
            SourceSpec::Mic { .. } => "mic",
            SourceSpec::App { .. } => "app",
            SourceSpec::System => "system",
        }
    }
}

/// Un bloc d'audio mono capturé, horodaté par rapport au début de l'enregistrement.
pub struct Chunk {
    /// Secondes écoulées depuis le début de l'enregistrement au moment de la réception.
    pub at: f64,
    pub samples: Vec<f32>,
}

/// Contexte passé à la boucle de capture.
pub struct CaptureCtx<'a> {
    pub started: Instant,
    pub stop: &'a AtomicBool,
    pub tx: Sender<Chunk>,
}

/// Nom lisible pour quelques applis connues.
pub fn friendly_name(exe: &str) -> String {
    let stem = exe.trim_end_matches(".exe");
    let known = match stem {
        "discord" | "discordptb" | "discordcanary" => "Discord",
        "chrome" => "Google Chrome",
        "msedge" => "Microsoft Edge",
        "firefox" => "Firefox",
        "brave" => "Brave",
        "opera" => "Opera",
        "teams" | "ms-teams" | "msteams" => "Microsoft Teams",
        "zoom" => "Zoom",
        "slack" => "Slack",
        "spotify" => "Spotify",
        "whatsapp" => "WhatsApp",
        "telegram" => "Telegram",
        "signal" => "Signal",
        "skype" => "Skype",
        "vlc" => "VLC",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_string();
    }
    let mut c = stem.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => exe.to_string(),
    }
}
