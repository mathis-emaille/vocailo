//! Each source has two threads: WASAPI capture sending timestamped chunks, and a writer (WAV mono
//! 16-bit 48 kHz) that flushes the header every second, so a crash loses at most ~1 s.
//!
//! Loopback delivers nothing while the app is silent: the writer compares each chunk's arrival time
//! with the samples already written and fills gaps with silence, keeping every track in sync with
//! the recording clock.

use crate::audio::{self, CaptureCtx, Chunk, SourceSpec, TrackHealth, SAMPLE_RATE};
use crate::session::{SessionMeta, Status, TrackMeta};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

struct ActiveTrack {
    meta: TrackMeta,
    level: Arc<AtomicU32>,
    error: Arc<Mutex<Option<String>>>,
    health: Arc<TrackHealth>,
    capture: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<Result<u64, String>>>,
}

pub struct ActiveRecording {
    pub id: String,
    pub dir: PathBuf,
    started: Instant,
    stop: Arc<AtomicBool>,
    end_at: Arc<AtomicU64>,
    tracks: Vec<ActiveTrack>,
    meta: SessionMeta,
}

#[derive(Serialize)]
pub struct TrackStatus {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub exe: Option<String>,
    pub level: f32,
    pub error: Option<String>,
    pub silent: bool,
}

#[derive(Serialize)]
pub struct RecordStatus {
    pub id: String,
    pub title: String,
    pub elapsed: f64,
    pub tracks: Vec<TrackStatus>,
}

#[derive(Serialize)]
pub struct StartResult {
    pub id: String,
    pub warnings: Vec<String>,
}

fn writer_thread(
    path: PathBuf,
    rx: mpsc::Receiver<Chunk>,
    level: Arc<AtomicU32>,
    end_at: Arc<AtomicU64>,
) -> Result<u64, String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).map_err(|e| e.to_string())?;
    let sr = SAMPLE_RATE as u64;
    let mut written: u64 = 0;
    let mut last_flush = Instant::now();
    let pad = |w: &mut hound::WavWriter<_>, n: u64| -> Result<(), String> {
        for _ in 0..n {
            w.write_sample(0i16).map_err(|e| e.to_string())?;
        }
        Ok(())
    };

    for chunk in rx {
        let n = chunk.samples.len() as u64;
        let expected_start = ((chunk.at * sr as f64) as u64).saturating_sub(n);
        // Gap over 100 ms: pad with silence (muted app, late stream start...).
        if expected_start > written + sr / 10 {
            let gap = expected_start - written;
            pad(&mut w, gap)?;
            written += gap;
        }
        let mut peak = 0f32;
        for &s in &chunk.samples {
            peak = peak.max(s.abs());
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).map_err(|e| e.to_string())?;
        }
        written += n;
        // Positive floats sort like their bits, so fetch_max works.
        level.fetch_max(peak.min(1.0).to_bits(), Ordering::Relaxed);
        if last_flush.elapsed() >= Duration::from_secs(1) {
            w.flush().map_err(|e| e.to_string())?;
            last_flush = Instant::now();
        }
    }
    // Pad to the end of the recording so all tracks have the same length.
    let end = (f64::from_bits(end_at.load(Ordering::SeqCst)) * sr as f64) as u64;
    if end > written {
        pad(&mut w, end - written)?;
        written = end;
    }
    w.finalize().map_err(|e| e.to_string())?;
    Ok(written)
}

impl ActiveRecording {
    pub fn start(
        root: &Path,
        sources: Vec<SourceSpec>,
        title: String,
        user_name: &str,
    ) -> Result<(Self, Vec<String>), String> {
        if sources.is_empty() {
            return Err(tr!("Aucune source sélectionnée.", "No source selected.", "No hay ninguna fuente seleccionada.", "Keine Quelle ausgewählt."));
        }
        let now = chrono::Local::now();
        let id = now.format("%Y-%m-%d_%H-%M-%S").to_string();
        let dir = root.join(&id);
        std::fs::create_dir_all(&dir).map_err(|e| tr!("Impossible de créer le dossier : {e}", "Could not create the folder: {e}", "No se pudo crear la carpeta: {e}", "Ordner konnte nicht erstellt werden: {e}"))?;

        let started = Instant::now();
        let stop = Arc::new(AtomicBool::new(false));
        let end_at = Arc::new(AtomicU64::new(0f64.to_bits()));
        let mut tracks = Vec::new();
        let mut warnings = Vec::new();

        let labels: Vec<String> = sources.iter().map(|s| s.label(user_name)).collect();
        let folders = crate::session::source_dirs(labels.iter().map(String::as_str));
        for (idx, (spec, folder)) in sources.into_iter().zip(folders).enumerate() {
            let tid = format!("{}{}", spec.kind(), idx + 1);
            let label = labels[idx].clone();
            // Relative to the session folder, with `/` (also valid on Windows).
            let wav = format!("{folder}/{folder}.wav");
            std::fs::create_dir_all(dir.join(&folder)).map_err(|e| tr!("Impossible de créer le dossier : {e}", "Could not create the folder: {e}", "No se pudo crear la carpeta: {e}", "Ordner konnte nicht erstellt werden: {e}"))?;
            let level = Arc::new(AtomicU32::new(0));
            let error = Arc::new(Mutex::new(None));
            let health = Arc::new(TrackHealth::default());
            let (tx, rx) = mpsc::channel::<Chunk>();
            let (ready_tx, ready_rx) = mpsc::channel();

            let writer = {
                let (path, level, end_at) = (dir.join(&wav), level.clone(), end_at.clone());
                std::thread::Builder::new()
                    .name(format!("writer-{tid}"))
                    .spawn(move || writer_thread(path, rx, level, end_at))
                    .map_err(|e| e.to_string())?
            };
            let capture = {
                let (stop, error, spec, health) = (stop.clone(), error.clone(), spec.clone(), health.clone());
                std::thread::Builder::new()
                    .name(format!("capture-{tid}"))
                    .spawn(move || {
                        let ctx = CaptureCtx { started, stop: &stop, tx, health: &health };
                        if let Err(e) = audio::capture_loop(&spec, ctx, ready_tx) {
                            *error.lock().unwrap() = Some(e);
                        }
                    })
                    .map_err(|e| e.to_string())?
            };

            match ready_rx.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(())) => tracks.push(ActiveTrack {
                    meta: TrackMeta { id: tid, kind: spec.kind().into(), label, exe: spec.exe(), wav, mp3: None, error: None, issues: Vec::new() },
                    level,
                    error,
                    health,
                    capture: Some(capture),
                    writer: Some(writer),
                }),
                other => {
                    let msg = match other {
                        Ok(Err(e)) => e,
                        _ => tr!("{label} : délai de démarrage dépassé", "{label}: timed out while starting", "{label}: tiempo de inicio agotado", "{label}: Zeitüberschreitung beim Start"),
                    };
                    warnings.push(msg);
                    let _ = capture.join();
                    let _ = writer.join();
                    let _ = std::fs::remove_dir_all(dir.join(&folder));
                }
            }
        }

        if tracks.is_empty() {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(warnings.join("\n"));
        }

        let title = if title.trim().is_empty() {
            {
                let d = now.format(crate::l10n::lang().pick(["%d/%m/%Y à %H:%M", "%Y-%m-%d %H:%M", "%d/%m/%Y a las %H:%M", "%d.%m.%Y um %H:%M"])).to_string();
                tr!("Appel du {d}", "Call on {d}", "Llamada del {d}", "Anruf vom {d}")
            }
        } else {
            title.trim().to_string()
        };
        let meta = SessionMeta {
            id: id.clone(),
            title,
            created_at: now.to_rfc3339(),
            status: Status::Recording,
            duration_s: 0.0,
            tracks: tracks.iter().map(|t| t.meta.clone()).collect(),
            mix: None,
            transcript: None,
            error: None,
            dir: dir.to_string_lossy().into_owned(),
            interrupted: false,
        };
        meta.save(&dir)?;
        Ok((Self { id, dir, started, stop, end_at, tracks, meta }, warnings))
    }

    pub fn status(&self) -> RecordStatus {
        RecordStatus {
            id: self.id.clone(),
            title: self.meta.title.clone(),
            elapsed: self.started.elapsed().as_secs_f64(),
            tracks: self
                .tracks
                .iter()
                .map(|t| TrackStatus {
                    id: t.meta.id.clone(),
                    kind: t.meta.kind.clone(),
                    label: t.meta.label.clone(),
                    exe: t.meta.exe.clone(),
                    level: f32::from_bits(t.level.swap(0, Ordering::Relaxed)),
                    error: t.error.lock().unwrap().clone(),
                    silent: t.health.silent.load(Ordering::Relaxed),
                })
                .collect(),
        }
    }

    /// Returns metadata with status `Finalizing`, ready for MP3 encoding.
    pub fn stop(mut self) -> SessionMeta {
        let elapsed = self.started.elapsed().as_secs_f64();
        self.end_at.store(elapsed.to_bits(), Ordering::SeqCst);
        self.stop.store(true, Ordering::SeqCst);
        for t in &mut self.tracks {
            if let Some(h) = t.capture.take() {
                let _ = h.join();
            }
        }
        let mut meta = self.meta.clone();
        for (t, m) in self.tracks.iter_mut().zip(meta.tracks.iter_mut()) {
            if let Some(h) = t.writer.take() {
                match h.join() {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => m.error = Some(e),
                    Err(_) => m.error = Some(tr!("L'écriture de la piste a planté", "Track writing crashed", "La escritura de la pista falló", "Schreiben der Spur ist abgestürzt")),
                }
            }
            if m.error.is_none() {
                m.error = t.error.lock().unwrap().clone();
            }
            m.issues = t.health.issues.lock().unwrap().clone();
        }
        meta.duration_s = elapsed;
        meta.status = Status::Finalizing;
        let _ = meta.save(&self.dir);
        meta
    }
}
