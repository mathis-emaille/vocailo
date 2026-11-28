//! Backend Linux : serveur PulseAudio ou PipeWire (via pipewire-pulse).
//!
//! On passe par les outils `pactl` et `parec` (paquet pulseaudio-utils) plutôt que par une
//! bibliothèque native : aucune dépendance de compilation, et le même code sert sous
//! PulseAudio et PipeWire.
//!
//! - Micro : `parec -d <source>`.
//! - Son système : moniteur de la sortie par défaut (`@DEFAULT_MONITOR@`).
//! - Application : `parec --monitor-stream=<index>` sur le flux de lecture de l'app. Le flux
//!   est surveillé : si l'app le recrée (relance, changement de sortie), on suit le nouveau.

use super::{friendly_name, AudioApp, CaptureCtx, Chunk, InputDevice, SourceSpec, SAMPLE_RATE};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const TOOLS_MISSING: &str = "pactl/parec introuvables : installez pulseaudio-utils (ou pipewire-pulse).";

fn pactl_json(args: &[&str]) -> Result<Value, String> {
    let out = Command::new("pactl")
        .args(["-f", "json"])
        .args(args)
        .output()
        .map_err(|_| TOOLS_MISSING.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| tr!("Sortie de pactl illisible : {e}", "Unreadable pactl output: {e}", "Salida de pactl ilegible: {e}", "pactl-Ausgabe unlesbar: {e}"))
}

/// Flux de lecture en cours : (index, exe en minuscules, nom lisible, actif).
struct SinkInput {
    index: u64,
    exe: String,
    name: String,
    active: bool,
}

fn sink_inputs() -> Result<Vec<SinkInput>, String> {
    let v = pactl_json(&["list", "sink-inputs"])?;
    let own = std::process::id().to_string();
    let mut out = Vec::new();
    for si in v.as_array().into_iter().flatten() {
        let props = &si["properties"];
        let prop = |k: &str| props[k].as_str().unwrap_or("").to_string();
        if prop("application.process.id") == own {
            continue;
        }
        let bin = prop("application.process.binary").to_lowercase();
        let app_name = prop("application.name");
        let exe = if bin.is_empty() { app_name.to_lowercase() } else { bin };
        if exe.is_empty() {
            continue;
        }
        let Some(index) = si["index"].as_u64() else { continue };
        let name = if app_name.is_empty() { friendly_name(&exe) } else { app_name };
        out.push(SinkInput { index, exe, name, active: !si["corked"].as_bool().unwrap_or(false) });
    }
    Ok(out)
}

pub fn list_apps() -> Result<Vec<AudioApp>, String> {
    let mut apps: HashMap<String, AudioApp> = HashMap::new();
    for si in sink_inputs()? {
        let e = apps.entry(si.exe.clone()).or_insert_with(|| AudioApp {
            exe: si.exe.clone(),
            name: si.name.clone(),
            active: false,
            running: true,
        });
        e.active |= si.active;
    }
    let mut v: Vec<_> = apps.into_values().collect();
    v.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(v)
}

pub fn list_input_devices() -> Result<Vec<InputDevice>, String> {
    let default = Command::new("pactl")
        .arg("get-default-source")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let v = pactl_json(&["list", "sources"])?;
    let mut out = Vec::new();
    for s in v.as_array().into_iter().flatten() {
        let id = s["name"].as_str().unwrap_or("").to_string();
        // Les moniteurs de sorties ne sont pas des micros.
        if id.is_empty() || id.ends_with(".monitor") {
            continue;
        }
        let name = s["description"].as_str().unwrap_or(&id).to_string();
        out.push(InputDevice { is_default: id == default, id, name });
    }
    Ok(out)
}

/// Meilleur flux de lecture pour un exécutable (un flux actif d'abord).
fn resolve_stream(exe: &str) -> Option<u64> {
    let mut v: Vec<_> = sink_inputs().ok()?.into_iter().filter(|s| s.exe == exe).collect();
    v.sort_by(|a, b| b.active.cmp(&a.active));
    v.first().map(|s| s.index)
}

fn stream_exists(index: u64) -> bool {
    sink_inputs().is_ok_and(|v| v.iter().any(|s| s.index == index))
}

/// Processus `parec` qui écrit du float 32 bits mono 48 kHz sur sa sortie standard.
struct Parec {
    child: Child,
    rx: Receiver<Vec<f32>>,
}

impl Parec {
    fn spawn(target: &[String]) -> Result<Self, String> {
        let mut child = Command::new("parec")
            .args(["--raw", "--format=float32le", "--channels=1", "--latency-msec=50"])
            .arg(format!("--rate={SAMPLE_RATE}"))
            .arg("--client-name=Vocailo")
            .args(target)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| TOOLS_MISSING.to_string())?;
        let mut stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; 4 * 4800];
            let mut rest: Vec<u8> = Vec::new();
            while let Ok(n) = stdout.read(&mut buf) {
                if n == 0 {
                    break;
                }
                rest.extend_from_slice(&buf[..n]);
                let whole = rest.len() / 4 * 4;
                let samples: Vec<f32> = rest[..whole]
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    .collect();
                rest.drain(..whole);
                if tx.send(samples).is_err() {
                    break;
                }
            }
        });
        // parec échoue tout de suite si la cible n'existe pas.
        std::thread::sleep(Duration::from_millis(150));
        if let Ok(Some(st)) = child.try_wait() {
            return Err(format!("parec s'est arrêté ({st})"));
        }
        Ok(Self { child, rx })
    }

    fn exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Parec {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn open(spec: &SourceSpec, stream: Option<u64>) -> Result<Parec, String> {
    let target = match spec {
        SourceSpec::Mic { device_id } => {
            vec!["-d".into(), device_id.clone().unwrap_or_else(|| "@DEFAULT_SOURCE@".into())]
        }
        SourceSpec::System => vec!["-d".into(), "@DEFAULT_MONITOR@".into()],
        SourceSpec::App { name, .. } => {
            let idx = stream.ok_or_else(|| format!("{name} ne joue aucun son : impossible de capturer son audio."))?;
            vec![format!("--monitor-stream={idx}")]
        }
    };
    Parec::spawn(&target).map_err(|e| tr!("Capture impossible : {e}", "Capture failed: {e}", "Captura imposible: {e}", "Aufnahme fehlgeschlagen: {e}"))
}

const WATCH_EVERY: Duration = Duration::from_secs(2);

/// Boucle de capture bloquante. Envoie `Ok(())` sur `ready` une fois le flux démarré.
pub fn capture_loop(
    spec: &SourceSpec,
    ctx: CaptureCtx,
    ready: Sender<Result<(), String>>,
) -> Result<(), String> {
    let app_exe = match spec {
        SourceSpec::App { exe, .. } => Some(exe.clone()),
        _ => None,
    };
    let mut stream = app_exe.as_deref().and_then(resolve_stream);
    let mut rec = match open(spec, stream) {
        Ok(p) => {
            let _ = ready.send(Ok(()));
            Some(p)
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
        if let Some(r) = &mut rec {
            match r.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(samples) => {
                    let at = ctx.started.elapsed().as_secs_f64();
                    if ctx.tx.send(Chunk { at, samples }).is_err() {
                        return Ok(());
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if app_exe.is_none() {
                        return Err(tr!("Flux audio interrompu : parec s'est arrêté.", "Audio stream interrupted: parec stopped.", "Flujo de audio interrumpido: parec se detuvo.", "Audiostream unterbrochen: parec wurde beendet."));
                    }
                    rec = None;
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(100));
        }

        let Some(exe) = &app_exe else { continue };
        if last_watch.elapsed() < WATCH_EVERY {
            continue;
        }
        last_watch = Instant::now();
        let lost = match &mut rec {
            Some(r) => r.exited() || !stream.is_some_and(stream_exists),
            None => true,
        };
        if lost {
            rec = None;
            stream = resolve_stream(exe);
            if stream.is_some() {
                rec = open(spec, stream).ok();
            }
        }
    }
}
