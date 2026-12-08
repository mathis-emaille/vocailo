//! Embedded local engine: Silero VAD, diarization (pyannote 3.0 segmentation + CAM++ embeddings
//! + AHC, ONNX Runtime), whisper.cpp (Vulkan GPU if available, else CPU).
//! Audio is cut into speech turns transcribed separately: no hallucination on silences, and the
//! language is detected per turn (mixed-language speech).

pub mod diarize;
pub mod hardware;
pub mod models;
pub mod stats;
pub mod vad;

use super::{chunks, RawSeg};
use crate::settings::Settings;
use hardware::Hardware;
use models::ModelInfo;
use stats::Timing;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::{Duration, Instant};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

const SR: f64 = chunks::SR as f64;
const PAD: f64 = 0.2;
const MAX_GAP: f64 = 1.0;
const MAX_REGION: f64 = 30.0;
/// Turns shorter than this (s) use the track's dominant language: detection is unreliable.
const SHORT_REGION: f64 = 4.0;

type Progress<'a> = &'a (dyn Fn(f32, &str) + Send + Sync);

struct Loaded {
    file: PathBuf,
    model_id: &'static str,
    /// Requested GPU: the cache key, even if loading fell back to CPU.
    want_gpu: bool,
    /// GPU actually used.
    gpu: bool,
    ctx: WhisperContext,
}

static ENGINE: Mutex<Option<Loaded>> = Mutex::new(None);
/// End of the last transcription. The model is freed after `IDLE_UNLOAD` without use.
static LAST_USED: Mutex<Option<Instant>> = Mutex::new(None);
static IDLE_WATCH: Once = Once::new();
/// Copy of the loaded (model, gpu), readable while a transcription holds `ENGINE`.
static BUSY_MODEL: Mutex<Option<(&'static str, bool)>> = Mutex::new(None);
/// Announced uses (dictation listening...): the model does not expire while non-zero.
static HOLDS: AtomicUsize = AtomicUsize::new(0);

/// Keeps the model loaded while alive. Dropping it restarts the expiry delay.
pub struct Hold(());
impl Drop for Hold {
    fn drop(&mut self) {
        *LAST_USED.lock().unwrap() = Some(Instant::now());
        HOLDS.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn hold() -> Hold {
    HOLDS.fetch_add(1, Ordering::SeqCst);
    Hold(())
}
const IDLE_UNLOAD: Duration = Duration::from_secs(5 * 60);

struct Touch;
impl Drop for Touch {
    fn drop(&mut self) {
        *LAST_USED.lock().unwrap() = Some(Instant::now());
    }
}

/// `try_lock`: a model in use is never freed.
fn watch_idle() {
    IDLE_WATCH.call_once(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(30));
            let idle = HOLDS.load(Ordering::SeqCst) == 0 && LAST_USED.lock().unwrap().is_some_and(|t| t.elapsed() >= IDLE_UNLOAD);
            if idle {
                if let Ok(mut g) = ENGINE.try_lock() {
                    *g = None;
                    *BUSY_MODEL.lock().unwrap() = None;
                    *LAST_USED.lock().unwrap() = None;
                }
            }
        });
    });
}
static HARDWARE: OnceLock<Hardware> = OnceLock::new();

pub fn hardware() -> &'static Hardware {
    HARDWARE.get_or_init(|| {
        whisper_rs::install_logging_hooks(); // silences whisper.cpp logs
        hardware::detect()
    })
}

/// The chosen model, or the recommended one for "auto".
pub fn resolve_model(s: &Settings) -> &'static ModelInfo {
    models::get(&s.local_model).unwrap_or_else(|| models::recommend(hardware()))
}

pub fn status(s: &Settings) -> Result<String, String> {
    let m = resolve_model(s);
    if !models::installed(m) {
        return Err({
            let (l, mb) = (m.label(), m.size_mb);
            tr!("Modèle « {l} » pas encore téléchargé ({mb} Mo).", "Model \"{l}\" not downloaded yet ({mb} MB).", "Modelo \"{l}\" aún no descargado ({mb} MB).", "Modell \"{l}\" noch nicht heruntergeladen ({mb} MB).")
        });
    }
    let hw = hardware();
    let accel = if hw.gpu_usable() && s.local_use_gpu {
        hw.best_gpu().map(|g| g.name.clone()).unwrap_or_default()
    } else {
        "CPU".into()
    };
    Ok({
        let l = m.label();
        tr!("Prêt : {l} sur {accel}", "Ready: {l} on {accel}", "Listo: {l} en {accel}", "Bereit: {l} auf {accel}")
    })
}

pub fn unload() {
    *ENGINE.lock().unwrap() = None;
    *BUSY_MODEL.lock().unwrap() = None;
}

/// Refused while the model is in use or held.
pub fn force_unload() -> Result<(), String> {
    let busy = || tr!("Modèle en cours d'utilisation", "Model in use", "Modelo en uso", "Modell wird verwendet");
    if HOLDS.load(Ordering::SeqCst) > 0 {
        return Err(busy());
    }
    let mut g = ENGINE.try_lock().map_err(|_| busy())?;
    *g = None;
    *BUSY_MODEL.lock().unwrap() = None;
    *LAST_USED.lock().unwrap() = None;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EngineInfo {
    pub model: Option<String>,
    pub gpu: bool,
    /// Model weights size (MB).
    pub model_mb: u64,
    pub in_use: bool,
    /// Seconds before automatic unload.
    pub expires_in: Option<u64>,
    pub vram: Option<hardware::VramUsage>,
}

pub fn engine_info() -> EngineInfo {
    let holds = HOLDS.load(Ordering::SeqCst) > 0;
    // Lock taken = transcription running: the model is loaded but unreadable here.
    let (model, locked) = match ENGINE.try_lock() {
        Ok(g) => (g.as_ref().map(|l| (l.model_id, l.gpu)), false),
        Err(_) => (BUSY_MODEL.lock().unwrap().clone(), true),
    };
    let m = model.and_then(|(id, _)| models::get(id));
    let expires_in = (!holds && !locked && m.is_some())
        .then(|| LAST_USED.lock().unwrap().map(|t| IDLE_UNLOAD.saturating_sub(t.elapsed()).as_secs()))
        .flatten();
    EngineInfo {
        model: m.map(|m| m.label().to_string()),
        gpu: model.is_some_and(|(_, g)| g),
        model_mb: m.map_or(0, |m| m.size_mb),
        in_use: holds || locked,
        expires_in,
        vram: hardware::vram_usage(),
    }
}

pub fn warm(s: &Settings) {
    let m = resolve_model(s);
    if !models::installed(m) {
        return;
    }
    let mut guard = ENGINE.lock().unwrap();
    if let Err(e) = ensure(&mut guard, s, m) {
        eprintln!("préchargement : {e}");
    }
}

/// Returns the load time (ms) if the model had to be loaded.
fn ensure(guard: &mut Option<Loaded>, s: &Settings, m: &'static ModelInfo) -> Result<Option<u64>, String> {
    let use_gpu = s.local_use_gpu && hardware().gpu_usable();
    let path = models::path_of(m);
    if !matches!(&*guard, Some(l) if l.file == path && l.want_gpu == use_gpu) {
        *BUSY_MODEL.lock().unwrap() = None;
        *guard = None; // free VRAM before loading another model
        let t0 = Instant::now();
        let mut l = load(&path, m.id, use_gpu)?;
        let ms = t0.elapsed().as_millis() as u64;
        stats::record_load(m.id, l.gpu, ms);
        l.model_id = m.id;
        l.want_gpu = use_gpu;
        *BUSY_MODEL.lock().unwrap() = Some((l.model_id, l.gpu));
        *guard = Some(l);
        watch_idle();
        return Ok(Some(ms));
    }
    Ok(None)
}

#[derive(Debug, Clone)]
struct Region {
    start: f64,
    end: f64,
    speaker: Option<String>,
}

pub enum Diar {
    Off,
    /// Run alongside the transcription, with an optional forced speaker count.
    Run(Option<u32>),
    /// Already running in the background (`prefetch_session`).
    Pre(Prefetch),
}

/// Diarization started ahead, during another track's transcription. Dropping it cancels the
/// work at the next batch/window boundary.
pub struct Prefetch {
    done: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    rx: Option<std::sync::mpsc::Receiver<Result<Vec<diarize::Turn>, String>>>,
}

impl Prefetch {
    /// `None` if already received.
    pub fn wait(&mut self) -> Option<Result<Vec<diarize::Turn>, String>> {
        self.rx.take().map(|rx| rx.recv().unwrap_or_else(|_| Err("diarisation interrompue".into())))
    }
}

impl Drop for Prefetch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// One diarization at a time, so session tracks do not compete for the CPU.
static DIAR_QUEUE: Mutex<()> = Mutex::new(());

/// Diarizes all session tracks in order in the background, while earlier tracks are transcribed.
///
/// `total`: voice count across the whole session. Without it, each track is sent as soon as it is
/// analyzed, with its detected count. With it, all tracks are analyzed first, then the total is
/// split between them (`diarize::split_total`).
pub fn prefetch_session(files: &[PathBuf], total: Option<u32>) -> Vec<Prefetch> {
    let n = files.len();
    let done: Vec<_> = (0..n).map(|_| Arc::new(AtomicU32::new(0))).collect();
    let cancel: Vec<_> = (0..n).map(|_| Arc::new(AtomicBool::new(false))).collect();
    let (txs, rxs): (Vec<_>, Vec<_>) = (0..n).map(|_| std::sync::mpsc::channel()).unzip();
    let (d, c, files) = (done.clone(), cancel.clone(), files.to_vec());
    std::thread::spawn(move || {
        let _queue = DIAR_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        // Exactly one message per track. A failed track is transcribed without speakers.
        let send = |i: usize, r: Result<Vec<diarize::Turn>, String>| {
            d[i].store(1000, Ordering::Relaxed);
            let _ = txs[i].send(r);
        };
        let mut analyses = Vec::with_capacity(n);
        for (i, file) in files.iter().enumerate() {
            if c.iter().any(|c| c.load(Ordering::Relaxed)) && total.is_some() {
                return; // the split needs every track
            }
            let analysis = if c[i].load(Ordering::Relaxed) {
                Err("diarisation annulée".to_string())
            } else {
                chunks::decode_mono_16k(file).and_then(|audio| diarize::analyze(&audio, &c[i], &|f| d[i].store((f * 1000.0) as u32, Ordering::Relaxed)))
            };
            match (total, analysis) {
                (None, Ok(a)) => send(i, Ok(a.map(|a| a.turns(None)).unwrap_or_default())),
                (None, Err(e)) => send(i, Err(e)),
                (Some(_), a) => analyses.push(a),
            }
        }
        let Some(total) = total else { return };
        if c.iter().any(|c| c.load(Ordering::Relaxed)) {
            return;
        }
        let refs: Vec<Option<&diarize::Analysis>> = analyses.iter().map(|a| a.as_ref().ok().and_then(|a| a.as_ref())).collect();
        let counts = diarize::split_total(&refs, total.max(1) as usize);
        for (i, a) in analyses.into_iter().enumerate() {
            send(i, a.map(|a| a.map(|a| a.turns(Some(counts[i]))).unwrap_or_default()));
        }
    });
    done.into_iter().zip(cancel).zip(rxs).map(|((done, cancel), rx)| Prefetch { done, cancel, rx: Some(rx) }).collect()
}

/// Blocking: run off the async runtime.
pub fn transcribe(s: &Settings, file: &Path, diarize: bool, speakers: Option<u32>, progress: Progress) -> Result<(Vec<RawSeg>, Timing), String> {
    transcribe_with(s, file, if diarize { Diar::Run(speakers) } else { Diar::Off }, progress)
}

pub fn transcribe_with(s: &Settings, file: &Path, diar: Diar, progress: Progress) -> Result<(Vec<RawSeg>, Timing), String> {
    installed_model(s)?;
    progress(0.02, &tr!("décodage audio", "decoding audio", "decodificando audio", "Audio dekodieren"));
    let t0 = Instant::now();
    let audio = chunks::decode_mono_16k(file)?;
    let decode_ms = t0.elapsed().as_millis() as u64;
    let (segs, mut timing) = run_pcm(s, &audio, diar, progress)?;
    timing.stages.decode_ms = decode_ms;
    Ok((segs, timing))
}

fn installed_model(s: &Settings) -> Result<&'static ModelInfo, String> {
    let m = resolve_model(s);
    if !models::installed(m) {
        let l = m.label();
        return Err(tr!("Le modèle « {l} » n'est pas téléchargé (Réglages, Transcription locale).", "The \"{l}\" model is not downloaded (Settings, Local transcription).", "El modelo \"{l}\" no está descargado (Ajustes, Transcripción local).", "Das Modell \"{l}\" ist nicht heruntergeladen (Einstellungen, Lokale Transkription)."));
    }
    Ok(m)
}

/// `audio` is mono 16 kHz. Model load time is counted separately in `Timing`.
///
/// Diarization (ONNX Runtime CPU) runs concurrently with Whisper, which transcribes the VAD turns;
/// each word then gets the voice speaking at its instant. A track takes the longer of the two
/// stages instead of their sum.
pub fn transcribe_pcm(s: &Settings, audio: &[f32], diarize: bool, speakers: Option<u32>, progress: Progress) -> Result<(Vec<RawSeg>, Timing), String> {
    run_pcm(s, audio, if diarize { Diar::Run(speakers) } else { Diar::Off }, progress)
}

fn run_pcm(s: &Settings, audio: &[f32], diar: Diar, progress: Progress) -> Result<(Vec<RawSeg>, Timing), String> {
    let m = installed_model(s)?;
    let diarize = !matches!(diar, Diar::Off);
    let duration = audio.len() as f64 / SR;
    let mut timing = Timing { model: m.id, gpu: s.local_use_gpu && hardware().gpu_usable(), audio_s: duration, ..Default::default() };

    let t_regions = Instant::now();
    progress(0.05, &tr!("détection de la parole", "detecting speech", "detectando voz", "Sprache erkennen"));
    let regions = merge(vad_regions(audio)?, duration);
    timing.stages.regions_ms = t_regions.elapsed().as_millis() as u64;
    if regions.is_empty() {
        return Ok((vec![], timing));
    }
    let total: f64 = regions.iter().map(|r| r.end - r.start).sum();

    // Progress of both computations in thousandths, combined into one.
    let (run, mut pre) = match diar {
        Diar::Off => (None, None),
        Diar::Run(n) => (Some(n), None),
        Diar::Pre(p) => (None, Some(p)),
    };
    let whisper_done = AtomicU32::new(0);
    let diar_done = pre.as_ref().map_or_else(|| Arc::new(AtomicU32::new(if diarize { 0 } else { 1000 })), |p| p.done.clone());
    let report = || {
        let (w, d) = (whisper_done.load(Ordering::Relaxed) as f32 / 1000.0, diar_done.load(Ordering::Relaxed) as f32 / 1000.0);
        let f = if diarize { 0.6 * w + 0.4 * d } else { w };
        let stage = if w < 1.0 { tr!("transcription", "transcribing", "transcribiendo", "Transkription") } else { tr!("séparation des voix", "separating voices", "separando voces", "Stimmen trennen") };
        progress(0.08 + 0.92 * f, &stage);
    };

    let cancel = AtomicBool::new(false);
    let (words, turns) = std::thread::scope(|sc| {
        let (report_ref, diar_ref, cancel_ref) = (&report, &diar_done, &cancel);
        let diar = run.map(|speakers| {
            sc.spawn(move || {
                diarize::turns(audio, speakers, cancel_ref, &|f| {
                    diar_ref.store((f * 1000.0) as u32, Ordering::Relaxed);
                    report_ref();
                })
            })
        });
        let blocks = pack(&regions, audio);
        let mut words = Vec::new();
        let mut done = 0.0;
        let res = decode(s, m, &blocks, &mut None, &mut Vec::new(), &mut words, &mut timing, &mut |speech| {
            done += speech;
            whisper_done.store((done / total * 1000.0) as u32, Ordering::Relaxed);
            report();
        });
        if res.is_err() {
            cancel.store(true, Ordering::Relaxed);
        }
        let t_wait = Instant::now();
        let turns = match diar {
            Some(h) => Some(h.join().unwrap_or_else(|_| Err("diarisation interrompue".into()))),
            None => pre.as_mut().and_then(Prefetch::wait),
        };
        report();
        timing.stages.regions_ms += t_wait.elapsed().as_millis() as u64;
        res.map(|_| (words, turns))
    })?;
    let turns = match turns {
        Some(Ok(t)) => Some(t),
        Some(Err(e)) => {
            eprintln!("diarisation indisponible ({e}), transcription sans locuteurs");
            None
        }
        None => None,
    };
    let mut out = group(words, |w| match &turns {
        Some(t) => diarize::speaker_at(t, w.at),
        None => None,
    });
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    timing.speech_s = total;
    timing.words = out.iter().map(|r| stats::count_words(&r.text)).sum();
    Ok((out, timing))
}

/// Whisper state kept across `decode` calls, with the model (file, GPU) that created it.
type KeptState = Option<(PathBuf, bool, WhisperState)>;

/// `state`, `lang_votes` and `words` carry over between calls so that `Live` gets the same result
/// over several calls as in one. The state matters: it holds the RNG of higher-temperature
/// retries, and a fresh state changes the text. `on_block` receives each block's speech duration.
#[allow(clippy::too_many_arguments)]
fn decode(s: &Settings, m: &'static ModelInfo, blocks: &[Block], state: &mut KeptState, lang_votes: &mut Vec<(String, f64)>, words: &mut Vec<Word>, timing: &mut Timing, on_block: &mut dyn FnMut(f64)) -> Result<(), String> {
    let mut guard = ENGINE.lock().unwrap();
    if let Some(ms) = ensure(&mut guard, s, m)? {
        timing.load_ms = Some(timing.load_ms.unwrap_or(0) + ms);
    }
    *LAST_USED.lock().unwrap() = None; // in use: no expiry
    let _touch = Touch; // restarts the delay on exit, even on error
    let loaded = guard.as_ref().unwrap();
    timing.gpu = loaded.gpu;
    let t_whisper = Instant::now();
    if !matches!(state, Some((f, g, _)) if *f == loaded.file && *g == loaded.gpu) {
        *state = Some((loaded.file.clone(), loaded.gpu, loaded.ctx.create_state().map_err(|e| format!("Whisper : {e}"))?));
    }
    let state = &mut state.as_mut().unwrap().2;
    let threads = hardware().threads.clamp(1, 8) as i32;
    let eot = loaded.ctx.token_eot();
    let mut block_id = words.last().map_or(0, |w| w.block + 1);

    for blk in blocks {
        let speech: f64 = blk.pieces.iter().map(|p| p.len).sum();
        let dominant = dominant_lang(&lang_votes);
        let mut lang = if speech < SHORT_REGION { dominant.clone() } else { None };
        // Detect the language before decoding to pick the prompt in that language.
        // Same detection as Whisper's "auto" mode.
        if lang.is_none() && state.pcm_to_mel(&blk.pcm, threads as usize).is_ok() {
            if let Ok((id, _)) = state.lang_detect(0, threads as usize) {
                lang = whisper_rs::get_lang_str(id).map(str::to_string);
            }
        }
        let lang = lang.as_deref().unwrap_or("auto");

        let mut p = if loaded.gpu {
            FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 })
        } else {
            FullParams::new(SamplingStrategy::Greedy { best_of: 5 })
        };
        p.set_n_threads(threads);
        p.set_language(Some(lang));
        p.set_translate(false);
        p.set_no_context(true);
        // Without a punctuated prompt, Large v3 often drops capitals and punctuation.
        // No prompt for other languages, to bias none.
        if let Some(prompt) = prompt_for(lang) {
            p.set_initial_prompt(prompt);
        }
        p.set_token_timestamps(true);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        state.full(p, &blk.pcm).map_err(|e| format!("Whisper : {e}"))?;

        let detected = whisper_rs::get_lang_str(state.full_lang_id_from_state()).map(str::to_string);
        if let Some(l) = &detected {
            if speech >= SHORT_REGION {
                lang_votes.push((l.clone(), speech));
            }
        }

        // Map each word back to its track time (DTW timestamps).
        for seg in state.as_iter() {
            let unsure = seg.no_speech_probability() > 0.8;
            for i in 0..seg.n_tokens() {
                let Some(tok) = seg.get_token(i) else { continue };
                if tok.token_id() >= eot {
                    continue; // special and timestamp tokens
                }
                let d = tok.token_data();
                let t = if d.t_dtw >= 0 { d.t_dtw as f64 / 100.0 } else { (d.t0 + d.t1) as f64 / 200.0 };
                let pi = blk.piece_at(t);
                let bytes = tok.to_bytes().unwrap_or_default().to_vec();
                words.push(Word { block: block_id, at: blk.to_source(pi, t), speaker: blk.pieces[pi].speaker.clone(), unsure, lang: detected.clone(), bytes });
            }
        }
        block_id += 1;
        on_block(speech);
    }
    timing.stages.whisper_ms += t_whisper.elapsed().as_millis() as u64;
    Ok(())
}

/// Streaming transcription for dictation: each block is transcribed as soon as later audio can no
/// longer change it. The result equals `transcribe_pcm` on the whole audio (without diarization).
/// At the end only the last block (28 s of speech at most) remains to transcribe.
///
/// Earlier blocks are final because a new turn can only extend the last merged turn (`merge`),
/// which is in the last block.
pub struct Live {
    s: Settings,
    m: &'static ModelInfo,
    vad: vad::SileroVad,
    audio: Vec<f32>,
    /// Samples already fed to the VAD.
    fed: usize,
    /// Raw VAD turns not yet transcribed.
    regions: Vec<Region>,
    state: KeptState,
    lang_votes: Vec<(String, f64)>,
    words: Vec<Word>,
    timing: Timing,
}

impl Live {
    pub fn new(s: &Settings) -> Result<Self, String> {
        let m = installed_model(s)?;
        let timing = Timing { model: m.id, gpu: s.local_use_gpu && hardware().gpu_usable(), ..Default::default() };
        Ok(Self { s: s.clone(), m, vad: vad::SileroVad::new()?, audio: Vec::new(), fed: 0, regions: Vec::new(), state: None, lang_votes: Vec::new(), words: Vec::new(), timing })
    }

    /// Mono 16 kHz. Blocking: transcribes the blocks that became final.
    pub fn push(&mut self, pcm: &[f32]) -> Result<(), String> {
        self.audio.extend_from_slice(pcm);
        let t = Instant::now();
        let mut found = false;
        while self.fed + vad::WINDOW <= self.audio.len() {
            self.vad.accept_waveform(&self.audio[self.fed..self.fed + vad::WINDOW])?;
            self.fed += vad::WINDOW;
            found |= drain_vad(&mut self.vad, &mut self.regions);
        }
        self.timing.stages.regions_ms += t.elapsed().as_millis() as u64;
        if found {
            self.commit(false)?;
        }
        Ok(())
    }

    /// Transcribes final blocks, or everything left if `last`.
    fn commit(&mut self, last: bool) -> Result<(), String> {
        let blocks = take_final(&mut self.regions, &self.audio, last);
        if blocks.is_empty() {
            return Ok(());
        }
        let mut speech = 0.0;
        decode(&self.s, self.m, &blocks, &mut self.state, &mut self.lang_votes, &mut self.words, &mut self.timing, &mut |sp| speech += sp)?;
        self.timing.speech_s += speech;
        Ok(())
    }

    pub fn finish(mut self) -> Result<(Vec<RawSeg>, Timing), String> {
        let t = Instant::now();
        if self.fed < self.audio.len() {
            self.vad.accept_waveform(&self.audio[self.fed..])?;
            self.fed = self.audio.len();
        }
        self.vad.flush()?;
        drain_vad(&mut self.vad, &mut self.regions);
        self.timing.stages.regions_ms += t.elapsed().as_millis() as u64;
        self.commit(true)?;
        let mut out = group(self.words, |w| w.speaker.clone());
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut timing = self.timing;
        timing.audio_s = self.audio.len() as f64 / SR;
        timing.words = out.iter().map(|r| stats::count_words(&r.text)).sum();
        Ok((out, timing))
    }
}

/// Removes and returns the final blocks of `regions` (all if `last`). The last block can still
/// grow, so its turns stay pending.
fn take_final(regions: &mut Vec<Region>, audio: &[f32], last: bool) -> Vec<Block> {
    let merged = merge(regions.clone(), audio.len() as f64 / SR);
    let mut blocks = pack(&merged, audio);
    if last {
        regions.clear();
        return blocks;
    }
    let Some(open) = blocks.pop() else { return blocks };
    let next = open.pieces[0].start;
    regions.retain(|r| (r.start - PAD).max(0.0) >= next - 1e-6);
    blocks
}

/// Decodes the first 5 s of `audio` with the real decoding strategy. A model's first GPU pass
/// prepares Vulkan pipelines for its size and beam search (up to 15 s for Small), which the
/// benchmark must not measure. Silence or greedy decoding would leave beam search unprepared.
fn warmup(audio: &[f32]) -> u64 {
    let g = ENGINE.lock().unwrap();
    let Some(loaded) = g.as_ref() else { return 0 };
    let t0 = Instant::now();
    if let Ok(mut state) = loaded.ctx.create_state() {
        let mut p = if loaded.gpu {
            FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 })
        } else {
            FullParams::new(SamplingStrategy::Greedy { best_of: 5 })
        };
        p.set_n_threads(hardware().threads.clamp(1, 8) as i32);
        p.set_token_timestamps(true);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        let _ = state.full(p, &audio[..audio.len().min(5 * chunks::SR as usize)]);
    }
    t0.elapsed().as_millis() as u64
}

/// Unloads, measures a cold load, warms up (not counted), then transcribes `audio` without
/// diarization. Refused if the engine is in use.
pub fn bench(s: &Settings, model: &str, audio: &[f32], source: &str, source_label: &str) -> Result<stats::Bench, String> {
    let m = models::get(model).ok_or_else(|| tr!("Modèle inconnu", "Unknown model", "Modelo desconocido", "Unbekanntes Modell"))?;
    if !models::installed(m) {
        let l = m.label();
        return Err(tr!("Le modèle « {l} » n'est pas téléchargé.", "The \"{l}\" model is not downloaded.", "El modelo \"{l}\" no está descargado.", "Das Modell \"{l}\" ist nicht heruntergeladen."));
    }
    let mut s = s.clone();
    s.local_model = m.id.into();
    force_unload()?;
    let load_ms = {
        let mut g = ENGINE.lock().unwrap();
        let ms = ensure(&mut g, &s, m)?.unwrap_or(0);
        *LAST_USED.lock().unwrap() = Some(Instant::now());
        ms
    };
    let warmup_ms = warmup(audio);
    let (segs, t) = transcribe_pcm(&s, audio, false, None, &|_, _| {})?;
    let text = segs.iter().map(|r| r.text.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    let b = stats::Bench { at: chrono::Local::now().to_rfc3339(), model: m.id.into(), gpu: t.gpu, source: source.into(), source_label: source_label.into(), load_ms, warmup_ms, audio_s: t.audio_s, words: t.words, stages: t.stages, text };
    stats::record_bench(b.clone());
    Ok(b)
}

/// Pause (s) that starts a new segment.
const MERGE_PAUSE: f64 = 1.5;

/// Punctuated prompt per Whisper language code: a style model, never output text.
fn prompt_for(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "fr" => "Bonjour, ça va ? Oui, très bien. Ok, on fait le call.",
        "en" => "Hi, how are you? Good, thanks. Okay, let's start the call.",
        "es" => "Hola, ¿qué tal? Bien, gracias. Vale, empezamos la llamada.",
        "de" => "Hallo, wie geht's? Gut, danke. Okay, fangen wir mit dem Call an.",
        "it" => "Ciao, come va? Bene, grazie. Ok, iniziamo la chiamata.",
        "pt" => "Olá, tudo bem? Tudo ótimo, obrigado. Ok, vamos começar a chamada.",
        "nl" => "Hallo, hoe gaat het? Goed, dank je. Oké, we beginnen met het gesprek.",
        _ => return None,
    })
}

struct Word {
    /// Source block: a segment never spans two blocks.
    block: usize,
    /// Track time (s).
    at: f64,
    speaker: Option<String>,
    unsure: bool,
    lang: Option<String>,
    bytes: Vec<u8>,
}

struct Cur {
    block: usize,
    speaker: Option<String>,
    start: f64,
    end: f64,
    unsure: bool,
    lang: Option<String>,
    bytes: Vec<u8>,
}

/// A segment ends when the block or voice changes, or after a pause over `MERGE_PAUSE`.
fn group(words: Vec<Word>, speaker: impl Fn(&Word) -> Option<String>) -> Vec<RawSeg> {
    let mut out = Vec::new();
    let flush = |c: Option<Cur>, out: &mut Vec<RawSeg>| {
        let Some(c) = c else { return };
        let text = String::from_utf8_lossy(&c.bytes).trim().to_string();
        if text.is_empty() || is_hallucination(&text) || (c.unsure && text.len() < 12) {
            return;
        }
        out.push(RawSeg {
            start: (c.start * 100.0).round() / 100.0,
            end: (c.end.max(c.start) * 100.0).round() / 100.0,
            speaker: c.speaker,
            text,
            lang: c.lang,
        });
    };
    let mut cur: Option<Cur> = None;
    for w in words {
        let spk = speaker(&w);
        match &mut cur {
            Some(c) if c.block == w.block && c.speaker == spk && w.at - c.end < MERGE_PAUSE => {
                c.end = w.at;
                c.unsure &= w.unsure;
                c.bytes.extend_from_slice(&w.bytes);
            }
            _ => {
                flush(cur.take(), &mut out);
                cur = Some(Cur { block: w.block, speaker: spk, start: w.at, end: w.at, unsure: w.unsure, lang: w.lang, bytes: w.bytes });
            }
        }
    }
    flush(cur, &mut out);
    out
}

/// `at`: position in the block, `start`: position in the track.
struct Piece {
    at: f64,
    start: f64,
    len: f64,
    speaker: Option<String>,
}

/// Several turns separated by 1 s of silence, up to 30 s. Whisper always encodes a 30 s window,
/// so packing avoids paying one pass per turn.
struct Block {
    pcm: Vec<f32>,
    pieces: Vec<Piece>,
}

impl Block {
    /// A word in the silence after a turn (punctuation, sentence end) stays attached to that turn.
    fn piece_at(&self, t: f64) -> usize {
        self.pieces.iter().rposition(|p| p.at <= t + 0.1).unwrap_or(0)
    }
    fn to_source(&self, pi: usize, t: f64) -> f64 {
        let p = &self.pieces[pi];
        p.start + (t - p.at).clamp(0.0, p.len)
    }
}

const BLOCK_GAP: f64 = 1.0;
const BLOCK_MAX: f64 = 28.0;

fn pack(regions: &[Region], audio: &[f32]) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut cur = Block { pcm: Vec::new(), pieces: Vec::new() };
    for r in regions {
        let len = r.end - r.start;
        let used = cur.pcm.len() as f64 / SR;
        if !cur.pieces.is_empty() && used + BLOCK_GAP + len > BLOCK_MAX {
            blocks.push(std::mem::replace(&mut cur, Block { pcm: Vec::new(), pieces: Vec::new() }));
        }
        if !cur.pieces.is_empty() {
            cur.pcm.resize(cur.pcm.len() + (BLOCK_GAP * SR) as usize, 0.0);
        }
        let at = cur.pcm.len() as f64 / SR;
        let (a, b) = ((r.start * SR) as usize, ((r.end * SR) as usize).min(audio.len()));
        cur.pcm.extend_from_slice(&audio[a.min(b)..b]);
        cur.pieces.push(Piece { at, start: r.start, len, speaker: r.speaker.clone() });
    }
    if !cur.pieces.is_empty() {
        blocks.push(cur);
    }
    for b in &mut blocks {
        if b.pcm.len() < (SR * 1.1) as usize {
            b.pcm.resize((SR * 1.1) as usize, 0.0); // whisper.cpp ignores inputs under 1 s
        }
    }
    blocks
}

fn load(path: &Path, model_id: &str, gpu: bool) -> Result<Loaded, String> {
    use whisper_rs::{DtwMode, DtwModelPreset, DtwParameters};
    let preset = match model_id {
        "small-q5" => DtwModelPreset::Small,
        id if id.contains("turbo") => DtwModelPreset::LargeV3Turbo,
        _ => DtwModelPreset::LargeV3,
    };
    let mut params = WhisperContextParameters::default();
    params.use_gpu(gpu);
    // Per-word DTW timestamps (needed to assign speakers) are incompatible with flash-attention.
    params.flash_attn(false);
    params.dtw_parameters(DtwParameters { mode: DtwMode::ModelPreset { model_preset: preset }, ..Default::default() });
    match WhisperContext::new_with_params(path, params) {
        Ok(ctx) => Ok(Loaded { file: path.to_path_buf(), model_id: "", want_gpu: gpu, gpu, ctx }),
        Err(e) if gpu => {
            eprintln!("GPU indisponible ({e}), repli sur le CPU");
            load(path, model_id, false)
        }
        Err(e) => Err(tr!("Chargement du modèle impossible : {e}", "Could not load the model: {e}", "No se pudo cargar el modelo: {e}", "Modell konnte nicht geladen werden: {e}")),
    }
}

fn dominant_lang(votes: &[(String, f64)]) -> Option<String> {
    let mut acc: Vec<(&str, f64)> = Vec::new();
    for (l, w) in votes {
        match acc.iter_mut().find(|(x, _)| x == l) {
            Some(e) => e.1 += w,
            None => acc.push((l, *w)),
        }
    }
    acc.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(l, _)| l.to_string())
}

/// Phrases Whisper invents on noise (subtitles from its training videos).
fn is_hallucination(t: &str) -> bool {
    let l = t.to_lowercase();
    const PATTERNS: &[&str] = &[
        "sous-titr", "amara.org", "merci d'avoir regard", "thanks for watching", "thank you for watching",
        "abonnez-vous", "subtitles by", "transcribed by", "♪",
    ];
    PATTERNS.iter().any(|p| l.contains(p))
}

/// Returns whether any turn was added.
fn drain_vad(vad: &mut vad::SileroVad, out: &mut Vec<Region>) -> bool {
    let mut any = false;
    while let Some((start, end)) = vad.pop() {
        out.push(Region { start, end, speaker: None });
        any = true;
    }
    any
}

fn vad_regions(audio: &[f32]) -> Result<Vec<Region>, String> {
    let mut vad = vad::SileroVad::new()?;
    let mut out = Vec::new();
    for w in audio.chunks(vad::WINDOW) {
        vad.accept_waveform(w)?;
        drain_vad(&mut vad, &mut out);
    }
    vad.flush()?;
    drain_vad(&mut vad, &mut out);
    Ok(out)
}

/// Pads each turn, then merges close turns of the same speaker.
fn merge(mut regions: Vec<Region>, duration: f64) -> Vec<Region> {
    regions.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<Region> = Vec::new();
    for mut r in regions {
        r.start = (r.start - PAD).max(0.0);
        r.end = (r.end + PAD).min(duration);
        if r.end - r.start < 0.3 {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.speaker == r.speaker && r.start - last.end < MAX_GAP && r.end - last.start <= MAX_REGION => {
                last.end = last.end.max(r.end);
            }
            _ => out.push(r),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_regions_and_maps_times_back() {
        let r = |s, e, sp: &str| Region { start: s, end: e, speaker: Some(sp.into()) };
        let audio = vec![0.0f32; (SR * 120.0) as usize];
        let blocks = pack(&[r(10.0, 12.0, "a"), r(50.0, 53.0, "b"), r(60.0, 85.0, "a")], &audio);
        assert_eq!(blocks.len(), 2);
        let b = &blocks[0];
        assert_eq!(b.pieces.len(), 2);
        // 2 s of "a", 1 s of silence, then "b" at 3 s in the block.
        assert_eq!(b.piece_at(3.5), 1);
        assert!((b.to_source(1, 3.5) - 50.5).abs() < 1e-6);
        assert_eq!(b.piece_at(2.2), 0);
    }

    #[test]
    fn merges_close_regions_of_same_speaker() {
        let r = |s, e, sp: &str| Region { start: s, end: e, speaker: Some(sp.into()) };
        let m = merge(vec![r(1.0, 2.0, "a"), r(2.5, 3.0, "a"), r(3.2, 4.0, "b"), r(10.0, 11.0, "b")], 20.0);
        assert_eq!(m.len(), 3);
        assert_eq!(m[0].speaker.as_deref(), Some("a"));
        assert!((m[0].end - 3.2).abs() < 1e-9);
    }

    #[test]
    fn prompt_only_for_known_languages() {
        assert!(prompt_for("en").unwrap().starts_with("Hi"));
        assert!(prompt_for("fr").unwrap().starts_with("Bonjour"));
        assert!(prompt_for("ja").is_none());
        assert!(prompt_for("auto").is_none());
    }

    #[test]
    fn dominant_language_is_weighted() {
        let v = vec![("fr".to_string(), 10.0), ("en".to_string(), 4.0), ("en".to_string(), 5.0)];
        assert_eq!(dominant_lang(&v).as_deref(), Some("fr"));
    }

    #[test]
    fn live_blocks_match_whole_audio() {
        let mut raw = Vec::new();
        let mut t = 0.3;
        let mut seed = 7u32;
        for _ in 0..60 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let len = 0.3 + (seed >> 16) as f64 % 120.0 / 10.0;
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let gap = 0.5 + (seed >> 16) as f64 % 25.0 / 10.0;
            raw.push(Region { start: t, end: t + len, speaker: None });
            t += len + gap;
        }
        let total = t + 1.0;
        let audio = vec![0.0f32; (SR * total) as usize];
        let sig = |b: &Block| b.pieces.iter().map(|p| ((p.start * 1000.0).round() as i64, (p.len * 1000.0).round() as i64)).collect::<Vec<_>>();
        let whole: Vec<_> = pack(&merge(raw.clone(), total), &audio).iter().map(sig).collect();

        // The VAD emits a turn 0.5 s after its end: received audio stops there.
        let mut pending = Vec::new();
        let mut live = Vec::new();
        for r in &raw {
            pending.push(r.clone());
            let now = ((r.end + 0.5) * SR) as usize;
            live.extend(take_final(&mut pending, &audio[..now.min(audio.len())], false).iter().map(sig));
        }
        live.extend(take_final(&mut pending, &audio, true).iter().map(sig));
        assert!(whole.len() > 3);
        assert_eq!(live, whole);
    }
}
