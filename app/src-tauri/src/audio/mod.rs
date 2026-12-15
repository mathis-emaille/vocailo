//! Each OS backend exposes `list_apps`, `list_input_devices` and `capture_loop`, a blocking
//! loop that delivers mono f32 at 48 kHz.
//! Windows: WASAPI process loopback. Linux: PulseAudio/PipeWire via `pactl` and `parec`.
//! macOS: Core Audio Process Taps (14.2+).

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::time::Instant;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{capture_loop, capturing, exe_path, list_apps, list_input_devices};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use self::macos::{capture_loop, exe_path, list_apps, list_input_devices};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::{capture_loop, list_apps, list_input_devices};

#[cfg(not(windows))]
pub fn capturing(_exe: &str) -> bool {
    false
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn exe_path(_exe: &str) -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod unsupported;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use self::unsupported::{capture_loop, list_apps, list_input_devices};

pub const SAMPLE_RATE: u32 = 48_000;

#[derive(Debug, Clone, Serialize)]
pub struct AudioApp {
    /// Lowercase exe name, the stable key ("discord.exe").
    pub exe: String,
    pub name: String,
    /// One of its audio sessions is playing sound now.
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

pub struct Chunk {
    /// Seconds since recording start, taken on reception.
    pub at: f64,
    pub samples: Vec<f32>,
}

pub struct CaptureCtx<'a> {
    pub started: Instant,
    pub stop: &'a AtomicBool,
    pub tx: Sender<Chunk>,
    pub health: &'a TrackHealth,
}

/// What the capture loop reports beside the audio: shown live, kept in the session.
#[derive(Default)]
pub struct TrackHealth {
    /// The source plays sound but nothing reaches the track, even after restarting the stream.
    pub silent: AtomicBool,
    pub issues: Mutex<Vec<String>>,
}

impl TrackHealth {
    pub fn note(&self, started: Instant, msg: String) {
        let s = started.elapsed().as_secs();
        self.issues.lock().unwrap().push(format!("{:02}:{:02} {msg}", s / 60, s % 60));
    }
    pub fn set_silent(&self, v: bool) {
        self.silent.store(v, Ordering::Relaxed);
    }
}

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
