//! Backend macOS : Core Audio + Core Audio Process Taps (macOS 14.2+).
//!
//! - Micro : périphérique d'entrée Core Audio (rééchantillonné en mono f32 @ 48 kHz si besoin).
//! - Son système : tap global Core Audio excluant les processus de Vocailo.
//! - Application : tap Core Audio mixant tous les processus de l'application (y compris ses helpers).
//!   Si l'application redémarre ou ouvre un nouveau helper audio, le tap est rouvert automatiquement.

use super::{friendly_name, AudioApp, CaptureCtx, Chunk, InputDevice, SourceSpec};
use crate::macos;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

unsafe extern "C" fn on_input_device(ud: *mut c_void, uid: *const c_char, name: *const c_char, is_default: bool) {
    let out = &mut *(ud as *mut Vec<InputDevice>);
    if uid.is_null() || name.is_null() {
        return;
    }
    let id = CStr::from_ptr(uid).to_string_lossy().into_owned();
    let name = CStr::from_ptr(name).to_string_lossy().into_owned();
    out.push(InputDevice { id, name, is_default });
}

pub fn list_input_devices() -> Result<Vec<InputDevice>, String> {
    let mut out = Vec::new();
    let rc = unsafe { macos::vocailo_mac_list_input_devices(on_input_device, (&mut out as *mut Vec<InputDevice>).cast()) };
    if rc != 0 {
        return Err(tr!(
            "Impossible de lister les périphériques d'entrée Core Audio.",
            "Failed to list Core Audio input devices.",
            "No se pudieron listar los dispositivos de entrada Core Audio.",
            "Core-Audio-Eingabegeräte konnten nicht aufgelistet werden."
        ));
    }
    Ok(out)
}

unsafe extern "C" fn on_audio_app(ud: *mut c_void, exe: *const c_char, name: *const c_char, active: bool) {
    let apps = &mut *(ud as *mut HashMap<String, AudioApp>);
    if exe.is_null() {
        return;
    }
    let key = CStr::from_ptr(exe).to_string_lossy().into_owned();
    if key.is_empty() {
        return;
    }
    let label = if name.is_null() {
        friendly_name(&key)
    } else {
        let s = CStr::from_ptr(name).to_string_lossy().into_owned();
        if s.is_empty() { friendly_name(&key) } else { s }
    };
    let entry = apps.entry(key.clone()).or_insert_with(|| AudioApp {
        exe: key,
        name: label,
        active: false,
        running: true,
    });
    entry.active |= active;
}

pub fn list_apps() -> Result<Vec<AudioApp>, String> {
    let mut apps: HashMap<String, AudioApp> = HashMap::new();
    let rc = unsafe { macos::vocailo_mac_list_audio_apps(on_audio_app, (&mut apps as *mut HashMap<String, AudioApp>).cast()) };
    if rc != 0 {
        return Err(tr!(
            "Impossible de lister les applications audio.",
            "Failed to list audio applications.",
            "No se pudieron listar las aplicaciones de audio.",
            "Audioanwendungen konnten nicht aufgelistet werden."
        ));
    }
    let mut v: Vec<_> = apps.into_values().collect();
    v.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(v)
}

pub fn exe_path(exe: &str) -> Option<PathBuf> {
    let c_exe = CString::new(exe).ok()?;
    let mut buf = [0u8; 2048];
    let ok = unsafe { macos::vocailo_mac_exe_path(c_exe.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
    if !ok {
        return None;
    }
    let s = unsafe { CStr::from_ptr(buf.as_ptr().cast()) }.to_string_lossy();
    (!s.is_empty()).then(|| PathBuf::from(s.as_ref()))
}

fn app_fingerprint(exe: &str) -> u64 {
    let Ok(c_exe) = CString::new(exe) else { return 0 };
    unsafe { macos::vocailo_mac_app_proc_fingerprint(c_exe.as_ptr()) }
}

unsafe extern "C" fn on_samples(ud: *mut c_void, samples: *const f32, count: usize) {
    if ud.is_null() || samples.is_null() || count == 0 {
        return;
    }
    let tx = &*(ud as *const Sender<Vec<f32>>);
    let slice = std::slice::from_raw_parts(samples, count);
    let _ = tx.send(slice.to_vec());
}

struct Stream {
    handle: *mut c_void,
    tx_raw: *mut Sender<Vec<f32>>,
    rx: Receiver<Vec<f32>>,
}

impl Stream {
    fn open(spec: &SourceSpec) -> Result<Self, String> {
        let (kind, target) = match spec {
            SourceSpec::Mic { device_id } => (0, device_id.as_deref()),
            SourceSpec::System => (1, None),
            SourceSpec::App { exe, .. } => (2, Some(exe.as_str())),
        };
        let c_target = target.and_then(|s| CString::new(s).ok());
        let target_ptr = c_target.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());

        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let tx_raw = Box::into_raw(Box::new(tx));
        let mut err_buf = [0u8; 512];

        let handle = unsafe {
            macos::vocailo_mac_capture_start(
                kind,
                target_ptr,
                on_samples,
                tx_raw.cast(),
                err_buf.as_mut_ptr().cast(),
                err_buf.len(),
            )
        };
        if handle.is_null() {
            unsafe { drop(Box::from_raw(tx_raw)) };
            let detail = unsafe { CStr::from_ptr(err_buf.as_ptr().cast()) }.to_string_lossy().into_owned();
            return Err(match spec {
                SourceSpec::App { name, .. } if detail.contains("not running") => tr!(
                    "{name} n'est pas lancé : impossible de capturer son audio.",
                    "{name} is not running: cannot capture its audio.",
                    "{name} no está en ejecución: no se puede capturar su audio.",
                    "{name} läuft nicht: Audio kann nicht aufgenommen werden."
                ),
                SourceSpec::App { name, .. } => tr!(
                    "Capture de {name} impossible (autorisation audio système macOS 14.2+ requise) : {detail}",
                    "Could not capture {name} (macOS 14.2+ system audio permission required): {detail}",
                    "No se pudo capturar {name} (se requiere permiso de audio del sistema macOS 14.2+): {detail}",
                    "{name} kann nicht aufgenommen werden (macOS 14.2+ Systemaudio-Berechtigung erforderlich): {detail}"
                ),
                _ => tr!(
                    "Initialisation audio impossible : {detail}",
                    "Audio initialization failed: {detail}",
                    "No se pudo inicializar el audio: {detail}",
                    "Audio-Initialisierung fehlgeschlagen: {detail}"
                ),
            });
        }
        Ok(Self { handle, tx_raw, rx })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // AudioDeviceStop dans le pont attend la fin du callback IOProc avant de rendre la main :
        // libérer tx_raw juste après est sans course.
        unsafe {
            macos::vocailo_mac_capture_stop(self.handle);
            drop(Box::from_raw(self.tx_raw));
        }
    }
}

const WATCH_EVERY: Duration = Duration::from_secs(2);

pub fn capture_loop(
    spec: &SourceSpec,
    ctx: CaptureCtx,
    ready: Sender<Result<(), String>>,
) -> Result<(), String> {
    let app_exe = match spec {
        SourceSpec::App { exe, .. } => Some(exe.clone()),
        _ => None,
    };
    let mut fp = app_exe.as_deref().map(app_fingerprint).unwrap_or(0);
    let mut stream = match Stream::open(spec) {
        Ok(s) => {
            let _ = ready.send(Ok(()));
            Some(s)
        }
        Err(e) => {
            let _ = ready.send(Err(e.clone()));
            return Err(e);
        }
    };
    let mut last_watch = Instant::now();

    loop {
        if ctx.stop.load(Ordering::Relaxed) {
            return Ok(());
        }

        if let Some(exe) = &app_exe {
            if last_watch.elapsed() >= WATCH_EVERY {
                last_watch = Instant::now();
                let cur = app_fingerprint(exe);
                if cur == 0 {
                    stream = None;
                    fp = 0;
                } else if cur != fp || stream.is_none() {
                    // L'application a redémarré ou lancé un nouveau processus audio : on rouvre le tap.
                    stream = None;
                    if let Ok(s) = Stream::open(spec) {
                        stream = Some(s);
                        fp = cur;
                    }
                }
            }
        }

        let Some(st) = &stream else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };

        match st.rx.recv_timeout(Duration::from_millis(100)) {
            Ok(samples) => {
                let at = ctx.started.elapsed().as_secs_f64();
                if ctx.tx.send(Chunk { at, samples }).is_err() {
                    return Ok(());
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if app_exe.is_some() {
                    stream = None;
                    fp = 0;
                    continue;
                }
                return Err(tr!(
                    "Flux audio interrompu.",
                    "Audio stream interrupted.",
                    "Flujo de audio interrumpido.",
                    "Audiostream unterbrochen."
                ));
            }
        }
    }
}
