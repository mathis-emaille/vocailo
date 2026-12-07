//! Diarisation d'une piste en Rust sur ONNX Runtime :
//! - segmentation pyannote 3.0 par lots de fenêtres de 10 s (pas de 2 s, décodage powerset) ;
//! - banc de filtres Kaldi (80 bandes mel) avec CMN sur les seules trames actives (évite la
//!   dérive due aux silences numériques exacts des applis VoIP comme Discord ou Teams) ;
//! - empreintes vocales 3D-Speaker CAM++ ;
//! - regroupement hiérarchique par centroïdes (style pyannote 3.1 : rattachement des petits
//!   groupes, gestion du nombre exact de locuteurs imposé) ;
//! - affectation contrainte par fenêtre et reconstruction par superposition avec lissage temporel.

use super::{hardware, models, vad};
use kodama::{linkage, Method, Step};
use ndarray::{s, Array1, Array2, Array3, ArrayView1, ArrayView2, Axis};
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use rustfft::{num_complex::Complex64, Fft, FftPlanner};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

const SEG_MODEL: &str = "segmentation-community-1.onnx";
const EMB_MODEL: &str = "campplus-voxceleb.onnx";

const SR: usize = 16_000;
const WINDOW_SAMPLES: usize = 10 * SR;
const STEP_S: f64 = 2.0;
const SEG_BATCH: usize = 16;

const FRAME_STEP: f64 = 270.0 / 16_000.0;
const FRAME_DUR: f64 = 721.0 / 16_000.0;

const MIN_ACTIVE_FBANK: usize = 25;
const MIN_CLEAN_S: f64 = 1.0;
const AHC_THRESHOLD: f32 = 0.70;
const MIN_CLUSTER_SIZE: usize = 12;
const SMOOTH_EPSILON: f32 = 0.1;
const MIN_TURN_S: f64 = 0.15;
const MERGE_GAP_S: f64 = 0.3;
/// En détection automatique, une voix qui parle moins longtemps au total n'est pas une personne
/// (bruit, souffle, écho). Vu sur un micro de 31 s de parole : 3 voix dont deux de 2 s.
const MIN_VOICE_S: f64 = 4.0;

/// Table powerset pyannote 3.0 (7 classes vers 3 locuteurs locaux).
const POWERSET: [[f32; 3]; 7] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 1.0, 0.0],
    [1.0, 0.0, 1.0],
    [0.0, 1.0, 1.0],
];

/// Tour de parole : début, fin (s), voix.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub start: f64,
    pub end: f64,
    pub speaker: String,
}

/// Diarisation complète d'une piste audio mono 16 kHz.
/// `cancel` interrompt entre deux lots/fenêtres ; `progress` reçoit l'avancement de 0 à 1.
pub fn turns(audio: &[f32], speakers: Option<u32>, cancel: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> Result<Vec<Turn>, String> {
    let out = match analyze(audio, cancel, progress)? {
        Some(a) => a.turns(speakers.map(|n| n as usize)),
        None => Vec::new(),
    };
    progress(1.0);
    Ok(out)
}

/// Piste analysée (segmentation et empreintes), voix pas encore regroupées. Une session
/// analyse toutes ses pistes avant de répartir entre elles un nombre total de voix.
pub struct Analysis {
    segs: Array3<f32>,
    embs: Array3<f32>,
    train: Array2<f32>,
    dendro: Dendro,
}

/// Regroupement hiérarchique des empreintes, calculé une fois par piste : la détection
/// automatique, la répartition d'un total et le regroupement final le partagent.
struct Dendro {
    /// Empreintes normalisées L2.
    norm: Array2<f32>,
    steps: Vec<Step<f32>>,
}

fn dendrogram(train: &Array2<f32>) -> Dendro {
    let norm = l2_normalize_rows(&train.view());
    let n = norm.nrows();
    let steps = if n < 2 {
        Vec::new()
    } else {
        let mut cond = condensed_euclidean(&norm);
        linkage(&mut cond, n, Method::Centroid).steps().to_vec()
    };
    Dendro { norm, steps }
}

/// Segmentation et empreintes d'une piste. `None` : rien d'exploitable (audio vide ou trop court).
/// `progress` va de 0 à 0,95.
pub fn analyze(audio: &[f32], cancel: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> Result<Option<Analysis>, String> {
    if audio.len() < 400 {
        return Ok(None);
    }
    let seg_path = models::diarization_path(SEG_MODEL)?;
    let emb_path = models::diarization_path(EMB_MODEL)?;
    let threads = (hardware().threads / 2).clamp(1, 8);

    let mut seg_sess = load_session(&seg_path, threads)?;
    let mut emb_sess = load_session(&emb_path, threads)?;

    let segs = run_segmentation(&mut seg_sess, audio, cancel, &|f| progress(0.25 * f))?;
    if cancel.load(Ordering::Relaxed) {
        return Err("diarisation annulée".into());
    }
    if segs.shape()[0] == 0 {
        return Ok(None);
    }

    let embs = run_embeddings(&mut emb_sess, audio, &segs, cancel, &|f| progress(0.25 + 0.70 * f))?;
    if cancel.load(Ordering::Relaxed) {
        return Err("diarisation annulée".into());
    }
    let train = collect_training(&segs, &embs, MIN_CLEAN_S);
    let dendro = dendrogram(&train);
    Ok(Some(Analysis { segs, embs, train, dendro }))
}

impl Analysis {
    /// Tours de parole, nombre de voix imposé ou détecté (`None`).
    pub fn turns(&self, speakers: Option<usize>) -> Vec<Turn> {
        match speakers {
            Some(n) => self.cluster(Some(n.max(1))),
            None => self.auto_turns(),
        }
    }

    fn cluster(&self, speakers: Option<usize>) -> Vec<Turn> {
        let centroids = cluster_embeddings(&self.train, &self.dendro, AHC_THRESHOLD, MIN_CLUSTER_SIZE, speakers);
        reconstruct_turns(&self.segs, &self.embs, &centroids)
    }

    /// Détection automatique, sans voix trop brèves (`MIN_VOICE_S`) : tant qu'il y en a, on
    /// regroupe avec autant de voix en moins. Le nombre de voix baisse à chaque tour.
    fn auto_turns(&self) -> Vec<Turn> {
        let mut turns = self.cluster(None);
        loop {
            let time = speaking_time(&turns);
            let tiny = time.values().filter(|&&t| t < MIN_VOICE_S).count();
            if tiny == 0 || time.len() <= 1 {
                return turns;
            }
            let next = self.cluster(Some((time.len() - tiny).max(1)));
            if speaking_time(&next).len() >= time.len() {
                return turns;
            }
            turns = next;
        }
    }

    /// Nombre de voix détecté sans consigne.
    fn auto_count(&self) -> usize {
        speaking_time(&self.auto_turns()).len()
    }

    /// Distances des fusions successives du dendrogramme (n - 1 valeurs pour n empreintes).
    fn heights(&self) -> Vec<f32> {
        self.dendro.steps.iter().map(|s| s.dissimilarity).collect()
    }
}

/// Répartit un nombre total de voix entre les pistes d'une session (micro et applications).
/// Une voix ne passe pas d'une piste à l'autre : chaque piste garde son propre regroupement.
/// Part de la détection automatique de chaque piste, puis fusionne les deux voix les plus
/// proches (toutes pistes confondues) tant qu'il y en a trop, ou sépare le groupe le plus
/// hétérogène tant qu'il en manque. Une piste avec de la parole garde au moins une voix.
pub fn split_total(tracks: &[Option<&Analysis>], total: usize) -> Vec<usize> {
    let info: Vec<(usize, usize, Vec<f32>)> = tracks
        .iter()
        .map(|a| match a {
            Some(a) if a.train.nrows() > 0 => (a.train.nrows(), a.auto_count(), a.heights()),
            _ => (0, 0, Vec::new()),
        })
        .collect();
    distribute(&info, total)
}

/// Cœur de `split_total` : (empreintes, voix détectées, distances des fusions) par piste.
fn distribute(tracks: &[(usize, usize, Vec<f32>)], total: usize) -> Vec<usize> {
    let mut k: Vec<usize> = tracks.iter().map(|&(n, auto, _)| if n == 0 { 0 } else { auto.clamp(1, n) }).collect();
    // Coût de passer de k à k - 1 voix : distance de la fusion suivante (indice n - k).
    let merge_cost = |i: usize, k: usize| tracks[i].2.get(tracks[i].0 - k).copied().unwrap_or(f32::INFINITY);
    // Gain de passer de k à k + 1 voix : distance de la dernière fusion faite (indice n - k - 1).
    let split_gain = |i: usize, k: usize| tracks[i].2.get(tracks[i].0 - k - 1).copied().unwrap_or(f32::NEG_INFINITY);
    while k.iter().sum::<usize>() > total {
        let Some(i) = (0..k.len()).filter(|&i| k[i] > 1).min_by(|&a, &b| merge_cost(a, k[a]).total_cmp(&merge_cost(b, k[b]))) else {
            break;
        };
        k[i] -= 1;
    }
    while k.iter().sum::<usize>() < total {
        let Some(i) = (0..k.len()).filter(|&i| k[i] > 0 && k[i] < tracks[i].0).max_by(|&a, &b| split_gain(a, k[a]).total_cmp(&split_gain(b, k[b]))) else {
            break;
        };
        k[i] += 1;
    }
    k
}

/// Temps de parole total par voix.
fn speaking_time(turns: &[Turn]) -> HashMap<&str, f64> {
    let mut time = HashMap::new();
    for t in turns {
        *time.entry(t.speaker.as_str()).or_default() += t.end - t.start;
    }
    time
}

/// Voix qui parle à l'instant `t` : le tour le plus court qui le contient (une brève
/// intervention l'emporte sur le long tour qu'elle coupe), sinon le tour le plus proche.
pub fn speaker_at(turns: &[Turn], t: f64) -> Option<String> {
    let inside = turns.iter().filter(|r| r.start <= t && t <= r.end).min_by(|a, b| (a.end - a.start).total_cmp(&(b.end - b.start)));
    let near = || turns.iter().min_by(|a, b| gap(a, t).total_cmp(&gap(b, t)));
    inside.or_else(near).map(|r| r.speaker.clone())
}

fn gap(r: &Turn, t: f64) -> f64 {
    (r.start - t).max(t - r.end).max(0.0)
}

// ------------------------------------------------------------------ ONNX Runtime

fn load_session(path: &Path, threads: usize) -> Result<Session, String> {
    let env = vad::ort_env()?;
    let b = Session::builder(env).map_err(|e| format!("diarisation : {e}"))?;
    let b = b.with_optimization_level(GraphOptimizationLevel::Level3).map_err(|e| format!("diarisation : {e}"))?;
    let b = b.with_intra_threads(threads).map_err(|e| format!("diarisation : {e}"))?;
    let mut b = b.with_inter_threads(1).map_err(|e| format!("diarisation : {e}"))?;
    b.commit_from_file(path).map_err(|e| format!("diarisation ({}) : {e}", path.display()))
}

fn run_segmentation(sess: &mut Session, audio: &[f32], cancel: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> Result<Array3<f32>, String> {
    let step_samples = (STEP_S * SR as f64).round() as usize;
    let n_chunks = if audio.len() <= WINDOW_SAMPLES {
        1
    } else {
        (audio.len() - WINDOW_SAMPLES).div_ceil(step_samples) + 1
    };

    let batch_limit = sess
        .inputs()
        .first()
        .and_then(|i| i.dtype().tensor_shape())
        .and_then(|s| s.first().copied())
        .filter(|&d| d > 0)
        .map_or(SEG_BATCH, |d| (d as usize).min(SEG_BATCH));

    let mut seg_out: Option<Array3<f32>> = None;
    let mut chunk_i = 0;
    while chunk_i < n_chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err("diarisation annulée".into());
        }
        let b = (n_chunks - chunk_i).min(batch_limit);
        let mut batch = Array3::<f32>::zeros((b, 1, WINDOW_SAMPLES));
        for bi in 0..b {
            let start = (chunk_i + bi) * step_samples;
            let end = (start + WINDOW_SAMPLES).min(audio.len());
            if start < end {
                batch.slice_mut(s![bi, 0, ..end - start]).assign(&ArrayView1::from(&audio[start..end]));
            }
        }
        let outputs = sess
            .run(ort::inputs![TensorRef::from_array_view(batch.view()).map_err(|e| e.to_string())?])
            .map_err(|e| format!("segmentation : {e}"))?;
        let logits = outputs[0].try_extract_array::<f32>().map_err(|e| e.to_string())?;
        let n_frames = logits.shape()[1];
        let n_classes = logits.shape()[2];
        if n_classes != POWERSET.len() {
            return Err(format!("segmentation : {n_classes} classes au lieu de 7"));
        }
        let out = seg_out.get_or_insert_with(|| Array3::<f32>::zeros((n_chunks, n_frames, 3)));
        for bi in 0..b {
            for f in 0..n_frames {
                let mut best_c = 0;
                let mut best_v = f32::NEG_INFINITY;
                for cl in 0..POWERSET.len() {
                    let v = logits[[bi, f, cl]];
                    if v > best_v {
                        best_v = v;
                        best_c = cl;
                    }
                }
                let p = POWERSET[best_c];
                out[[chunk_i + bi, f, 0]] = p[0];
                out[[chunk_i + bi, f, 1]] = p[1];
                out[[chunk_i + bi, f, 2]] = p[2];
            }
        }
        chunk_i += b;
        progress(chunk_i as f32 / n_chunks as f32);
    }
    Ok(seg_out.unwrap_or_else(|| Array3::zeros((0, 0, 3))))
}

// ------------------------------------------------------------------ banc de filtres Kaldi + empreintes

struct Fbank {
    fft: Arc<dyn Fft<f64>>,
    hamming: Vec<f64>,
    mel_bins: Vec<(usize, Vec<f32>)>,
}

static FBANK: OnceLock<Fbank> = OnceLock::new();

fn fbank() -> &'static Fbank {
    FBANK.get_or_init(Fbank::new)
}

impl Fbank {
    fn new() -> Self {
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(512);
        let hamming: Vec<f64> = (0..400).map(|n| 0.54 - 0.46 * (std::f64::consts::TAU * n as f64 / 399.0).cos()).collect();
        let mel = |f: f64| 1127.0 * (1.0 + f / 700.0).ln();
        let mel_low = mel(20.0);
        let mel_high = mel(8000.0);
        let delta = (mel_high - mel_low) / 81.0;
        let fft_bin_width = 16000.0 / 512.0;
        let mut mel_bins = Vec::with_capacity(80);
        for m in 0..80 {
            let left = mel_low + m as f64 * delta;
            let center = mel_low + (m + 1) as f64 * delta;
            let right = mel_low + (m + 2) as f64 * delta;
            let mut first = None;
            let mut weights = Vec::new();
            for k in 0..256 {
                let mf = mel(k as f64 * fft_bin_width);
                let w = ((mf - left) / (center - left)).min((right - mf) / (right - center)).max(0.0) as f32;
                if w > 0.0 {
                    if first.is_none() {
                        first = Some(k);
                    }
                    weights.push(w);
                } else if first.is_some() {
                    break;
                }
            }
            mel_bins.push((first.unwrap_or(0), weights));
        }
        Self { fft, hamming, mel_bins }
    }

    /// Log-mel Kaldi brut `[T, 80]` sans soustraction de moyenne.
    fn compute_raw(&self, audio: &[f32]) -> Array2<f32> {
        if audio.len() < 400 {
            return Array2::zeros((0, 80));
        }
        let n_frames = (audio.len() - 400) / 160 + 1;
        let mut out = Array2::<f32>::zeros((n_frames, 80));
        let mut buf = vec![Complex64::default(); 512];
        let mut scratch = vec![Complex64::default(); self.fft.get_inplace_scratch_len()];
        let mut spec = [0.0f32; 257];

        for frame in 0..n_frames {
            let start = frame * 160;
            let samples = &audio[start..start + 400];
            let mean = samples.iter().map(|&s| s as f64 * 32768.0).sum::<f64>() / 400.0;
            let mut prev = samples[0] as f64 * 32768.0 - mean;
            for i in 0..400 {
                let c = samples[i] as f64 * 32768.0 - mean;
                buf[i] = Complex64::new((c - 0.97 * prev) * self.hamming[i], 0.0);
                prev = c;
            }
            buf[400..].fill(Complex64::default());
            self.fft.process_with_scratch(&mut buf, &mut scratch);
            for k in 0..257 {
                spec[k] = (buf[k].re * buf[k].re + buf[k].im * buf[k].im) as f32;
            }
            for (m, (first, weights)) in self.mel_bins.iter().enumerate() {
                let mut e = 0.0f32;
                for (i, &w) in weights.iter().enumerate() {
                    e += spec[*first + i] * w;
                }
                out[[frame, m]] = e.max(f32::EPSILON).ln();
            }
        }
        out
    }

    /// Soustrait la moyenne par bande mel (CMN). Appliqué uniquement sur les trames de parole
    /// actives pour rester insensible aux silences numériques exacts des applis VoIP.
    fn subtract_mean(mut feat: Array2<f32>) -> Array2<f32> {
        let t = feat.nrows();
        if t == 0 {
            return feat;
        }
        for mut col in feat.columns_mut() {
            let mean = (col.iter().map(|&v| v as f64).sum::<f64>() / t as f64) as f32;
            col.mapv_inplace(|v| v - mean);
        }
        feat
    }
}

fn run_embeddings(sess: &mut Session, audio: &[f32], segs: &Array3<f32>, cancel: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> Result<Array3<f32>, String> {
    let (n_chunks, n_seg_frames, n_local) = segs.dim();
    let step_samples = (STEP_S * SR as f64).round() as usize;
    let fb = fbank();
    let mut embs: Option<Array3<f32>> = None;
    let mut win_buf = vec![0.0f32; WINDOW_SAMPLES];

    for c in 0..n_chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err("diarisation annulée".into());
        }
        let any_active = (0..n_local).any(|s_idx| segs.slice(s![c, .., s_idx]).iter().any(|&v| v > 0.5));
        if any_active {
            let start = c * step_samples;
            let end = (start + WINDOW_SAMPLES).min(audio.len());
            win_buf.fill(0.0);
            if start < end {
                win_buf[..end - start].copy_from_slice(&audio[start..end]);
            }
            let raw_fb = fb.compute_raw(&win_buf);
            let n_fb = raw_fb.nrows();
            let single: Vec<bool> = segs.slice(s![c, .., ..]).rows().into_iter().map(|r| (r.iter().sum::<f32>() - 1.0).abs() < 1e-6).collect();

            for s_idx in 0..n_local {
                // Trames propres (un seul locuteur actif) d'abord ; repli sur toutes les trames actives si trop court.
                let mut idx: Vec<usize> = (0..n_fb)
                    .filter(|&fb_i| {
                        let sf = (fb_i * n_seg_frames) / n_fb;
                        single[sf] && segs[[c, sf, s_idx]] > 0.5
                    })
                    .collect();
                if idx.len() < MIN_ACTIVE_FBANK {
                    idx = (0..n_fb)
                        .filter(|&fb_i| {
                            let sf = (fb_i * n_seg_frames) / n_fb;
                            segs[[c, sf, s_idx]] > 0.5
                        })
                        .collect();
                }
                if idx.len() < MIN_ACTIVE_FBANK {
                    continue;
                }
                let mut feat = Array2::<f32>::zeros((idx.len(), 80));
                for (row, &fb_i) in idx.iter().enumerate() {
                    feat.row_mut(row).assign(&raw_fb.row(fb_i));
                }
                let feat = Fbank::subtract_mean(feat).insert_axis(Axis(0));
                let outputs = sess
                    .run(ort::inputs![TensorRef::from_array_view(feat.view()).map_err(|e| e.to_string())?])
                    .map_err(|e| format!("empreinte vocale : {e}"))?;
                let vec = outputs[0].try_extract_array::<f32>().map_err(|e| e.to_string())?;
                let dim = *vec.shape().last().unwrap_or(&0);
                if dim == 0 {
                    continue;
                }
                let arr = embs.get_or_insert_with(|| Array3::<f32>::from_elem((n_chunks, n_local, dim), f32::NAN));
                for (d, &v) in vec.iter().take(dim).enumerate() {
                    arr[[c, s_idx, d]] = v;
                }
            }
        }
        progress((c + 1) as f32 / n_chunks as f32);
    }
    Ok(embs.unwrap_or_else(|| Array3::from_elem((n_chunks, n_local, 0), f32::NAN)))
}

// ------------------------------------------------------------------ regroupement AHC (pyannote 3.1)

fn l2_normalize_rows(m: &ArrayView2<f32>) -> Array2<f32> {
    let mut out = m.to_owned();
    for mut r in out.rows_mut() {
        let n = r.dot(&r).sqrt();
        if n > 1e-12 {
            r /= n;
        }
    }
    out
}

fn cosine_sim(a: &ArrayView1<f32>, b: &ArrayView1<f32>) -> f32 {
    let na = a.dot(a).sqrt();
    let nb = b.dot(b).sqrt();
    if na > 1e-12 && nb > 1e-12 {
        (a.dot(b) / (na * nb)).clamp(-1.0, 1.0)
    } else {
        -1.0
    }
}

fn condensed_euclidean(norm: &Array2<f32>) -> Vec<f32> {
    let n = norm.nrows();
    let mut cond = Vec::with_capacity(n * (n.saturating_sub(1)) / 2);
    for i in 0..n {
        let ri = norm.row(i);
        for j in (i + 1)..n {
            let rj = norm.row(j);
            let d2: f32 = ri.iter().zip(rj.iter()).map(|(a, b)| (a - b) * (a - b)).sum();
            cond.push(d2.sqrt());
        }
    }
    cond
}

fn uf_find(p: &mut [usize], mut x: usize) -> usize {
    while p[x] != x {
        p[x] = p[p[x]];
        x = p[x];
    }
    x
}

fn uf_labels(n: usize, parent: &mut [usize]) -> Vec<usize> {
    let mut map = HashMap::new();
    (0..n)
        .map(|i| {
            let r = uf_find(parent, i);
            let next = map.len();
            *map.entry(r).or_insert(next)
        })
        .collect()
}

/// Découpe du dendrogramme par distance maximale de sous-arbre (équivalent `scipy.cluster.hierarchy.fcluster`).
fn fcluster_distance(n: usize, steps: &[Step<f32>], threshold: f32) -> Vec<usize> {
    let total = n + steps.len();
    let mut max_d = vec![0.0f32; total];
    for (i, st) in steps.iter().enumerate() {
        max_d[n + i] = st.dissimilarity.max(max_d[st.cluster1]).max(max_d[st.cluster2]);
    }
    let mut parent: Vec<usize> = (0..total).collect();
    for (i, st) in steps.iter().enumerate() {
        if max_d[n + i] <= threshold {
            let r1 = uf_find(&mut parent, st.cluster1);
            let r2 = uf_find(&mut parent, st.cluster2);
            parent[r1] = n + i;
            parent[r2] = n + i;
        }
    }
    uf_labels(n, &mut parent)
}

/// Découpe du dendrogramme à l'étape `iter_idx` (fusions 0..=iter_idx).
fn fcluster_iteration(n: usize, steps: &[Step<f32>], iter_idx: usize) -> Vec<usize> {
    let total = n + steps.len();
    let mut parent: Vec<usize> = (0..total).collect();
    for (i, st) in steps.iter().enumerate() {
        if i <= iter_idx {
            let r1 = uf_find(&mut parent, st.cluster1);
            let r2 = uf_find(&mut parent, st.cluster2);
            parent[r1] = n + i;
            parent[r2] = n + i;
        }
    }
    uf_labels(n, &mut parent)
}

fn collect_training(segs: &Array3<f32>, embs: &Array3<f32>, min_clean_s: f64) -> Array2<f32> {
    let min_frames = (min_clean_s / FRAME_STEP).floor() as f32;
    let (n_chunks, _, n_local) = segs.dim();
    let dim = embs.shape()[2];
    if dim == 0 {
        return Array2::zeros((0, 0));
    }
    let mut rows = Vec::new();
    for c in 0..n_chunks {
        let single: Vec<bool> = segs.slice(s![c, .., ..]).rows().into_iter().map(|r| (r.iter().sum::<f32>() - 1.0).abs() < 1e-6).collect();
        for s_idx in 0..n_local {
            let clean: f32 = segs.slice(s![c, .., s_idx]).iter().zip(single.iter()).filter(|&(_, &ok)| ok).map(|(&v, _)| v).sum();
            let emb = embs.slice(s![c, s_idx, ..]);
            if clean >= min_frames && emb.iter().all(|v| v.is_finite()) {
                rows.extend(emb.iter().copied());
            }
        }
    }
    // Repli si l'audio est très court et qu'aucun tour n'atteint `min_clean_s`.
    if rows.is_empty() {
        for c in 0..n_chunks {
            for s_idx in 0..n_local {
                let emb = embs.slice(s![c, s_idx, ..]);
                if emb.iter().all(|v| v.is_finite()) {
                    rows.extend(emb.iter().copied());
                }
            }
        }
    }
    let n = rows.len() / dim;
    Array2::from_shape_vec((n, dim), rows).unwrap_or_else(|_| Array2::zeros((0, dim)))
}

fn cluster_embeddings(train: &Array2<f32>, dendro: &Dendro, threshold: f32, min_cluster_size_cfg: usize, num_speakers: Option<usize>) -> Array2<f32> {
    let (n, dim) = train.dim();
    if n == 0 || dim == 0 {
        return Array2::zeros((0, dim));
    }
    if n == 1 || num_speakers == Some(1) {
        return train.mean_axis(Axis(0)).unwrap().insert_axis(Axis(0));
    }

    let (norm, steps) = (&dendro.norm, dendro.steps.as_slice());
    let min_cs = min_cluster_size_cfg.min((0.1 * n as f64).round().max(1.0) as usize);

    let split_sizes = |cl: &[usize]| -> (Vec<usize>, Vec<usize>) {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for &c in cl {
            *counts.entry(c).or_default() += 1;
        }
        let large = counts.iter().filter(|&(_, &v)| v >= min_cs).map(|(&k, _)| k).collect();
        let small = counts.iter().filter(|&(_, &v)| v < min_cs).map(|(&k, _)| k).collect();
        (large, small)
    };

    let mut clusters = fcluster_distance(n, steps, threshold);
    let (mut large, mut small) = split_sizes(&clusters);

    if let Some(target) = num_speakers {
        let target = target.clamp(1, n);
        if large.len() != target {
            let mut order: Vec<usize> = (0..steps.len()).collect();
            order.sort_by(|&a, &b| (steps[a].dissimilarity - threshold).abs().total_cmp(&(steps[b].dissimilarity - threshold).abs()));
            let mut best_it = steps.len() - 1;
            let mut best_diff = usize::MAX;
            for &it in &order {
                if steps[it].size < min_cs {
                    continue;
                }
                let cl = fcluster_iteration(n, steps, it);
                let (lg, _) = split_sizes(&cl);
                let diff = lg.len().abs_diff(target);
                if diff < best_diff {
                    best_diff = diff;
                    best_it = it;
                }
                if diff == 0 {
                    break;
                }
            }
            clusters = fcluster_iteration(n, steps, best_it);
            (large, small) = split_sizes(&clusters);
        }
    }

    let labels: Vec<usize> = if large.is_empty() {
        vec![0; n]
    } else {
        let mean_of = |cid: usize| -> Array1<f32> {
            let mut acc = Array1::<f32>::zeros(dim);
            let mut cnt = 0usize;
            for (i, &c) in clusters.iter().enumerate() {
                if c == cid {
                    acc += &norm.row(i);
                    cnt += 1;
                }
            }
            if cnt > 0 {
                acc /= cnt as f32;
            }
            acc
        };
        let lg_cents: Vec<Array1<f32>> = large.iter().map(|&k| mean_of(k)).collect();
        let mut remap = HashMap::new();
        for (ni, &k) in large.iter().enumerate() {
            remap.insert(k, ni);
        }
        for &sk in &small {
            let sc = mean_of(sk);
            let best = (0..lg_cents.len())
                .max_by(|&a, &b| cosine_sim(&sc.view(), &lg_cents[a].view()).total_cmp(&cosine_sim(&sc.view(), &lg_cents[b].view())))
                .unwrap();
            remap.insert(sk, best);
        }
        clusters.into_iter().map(|c| remap[&c]).collect()
    };

    let n_cl = labels.iter().copied().max().unwrap_or(0) + 1;
    let mut centroids = Array2::<f32>::zeros((n_cl, dim));
    let mut counts = vec![0usize; n_cl];
    for (i, &k) in labels.iter().enumerate() {
        for d in 0..dim {
            centroids[[k, d]] += train[[i, d]];
        }
        counts[k] += 1;
    }
    for k in 0..n_cl {
        if counts[k] > 0 {
            for d in 0..dim {
                centroids[[k, d]] /= counts[k] as f32;
            }
        }
    }
    centroids
}

// ------------------------------------------------------------------ affectation et reconstruction

/// Affectation optimale sans doublon pour une fenêtre (au plus 3 locuteurs locaux).
fn constrained_assign(scores: &Array2<f32>, active: &[usize]) -> Vec<(usize, usize)> {
    let k = scores.ncols();
    if active.is_empty() || k == 0 {
        return Vec::new();
    }
    match active.len() {
        1 => {
            let s = active[0];
            let bk = (0..k).max_by(|&a, &b| scores[[s, a]].total_cmp(&scores[[s, b]])).unwrap();
            vec![(s, bk)]
        }
        2 if k >= 2 => {
            let (s0, s1) = (active[0], active[1]);
            let mut best = (f32::NEG_INFINITY, 0, 1);
            for c0 in 0..k {
                for c1 in 0..k {
                    if c0 == c1 {
                        continue;
                    }
                    let sc = scores[[s0, c0]] + scores[[s1, c1]];
                    if sc > best.0 {
                        best = (sc, c0, c1);
                    }
                }
            }
            vec![(s0, best.1), (s1, best.2)]
        }
        3 if k >= 3 => {
            let (s0, s1, s2) = (active[0], active[1], active[2]);
            let mut best = (f32::NEG_INFINITY, 0, 1, 2);
            for c0 in 0..k {
                for c1 in 0..k {
                    if c1 == c0 {
                        continue;
                    }
                    for c2 in 0..k {
                        if c2 == c0 || c2 == c1 {
                            continue;
                        }
                        let sc = scores[[s0, c0]] + scores[[s1, c1]] + scores[[s2, c2]];
                        if sc > best.0 {
                            best = (sc, c0, c1, c2);
                        }
                    }
                }
            }
            vec![(s0, best.1), (s1, best.2), (s2, best.3)]
        }
        _ => active
            .iter()
            .map(|&s| {
                let bk = (0..k).max_by(|&a, &b| scores[[s, a]].total_cmp(&scores[[s, b]])).unwrap();
                (s, bk)
            })
            .collect(),
    }
}

fn reconstruct_turns(segs: &Array3<f32>, embs: &Array3<f32>, centroids: &Array2<f32>) -> Vec<Turn> {
    let (n_chunks, n_frames, n_local) = segs.dim();
    let n_clusters = centroids.nrows();
    if n_chunks == 0 || n_frames == 0 || n_clusters == 0 {
        return Vec::new();
    }

    let mut hard = Array2::<i32>::from_elem((n_chunks, n_local), -2);
    for c in 0..n_chunks {
        let mut active = Vec::new();
        let mut scores = Array2::<f32>::from_elem((n_local, n_clusters), f32::NEG_INFINITY);
        for s_idx in 0..n_local {
            let act: f32 = segs.slice(s![c, .., s_idx]).sum();
            let emb = embs.slice(s![c, s_idx, ..]);
            if act > 0.0 && !emb.is_empty() && emb.iter().all(|v| v.is_finite()) {
                active.push(s_idx);
                for k in 0..n_clusters {
                    scores[[s_idx, k]] = 1.0 + cosine_sim(&emb, &centroids.row(k));
                }
            }
        }
        for (s_idx, k) in constrained_assign(&scores, &active) {
            hard[[c, s_idx]] = k as i32;
        }
    }

    let last_start = (((n_chunks - 1) as f64 * STEP_S) / FRAME_STEP).round() as usize;
    let total_frames = last_start + n_frames;
    let mut spk_cnt_sum = vec![0.0f32; total_frames];
    let mut weights = vec![0.0f32; total_frames];
    let mut act = Array2::<f32>::zeros((total_frames, n_clusters));

    for c in 0..n_chunks {
        let sf = ((c as f64 * STEP_S) / FRAME_STEP).round() as usize;
        for f in 0..n_frames {
            let gf = sf + f;
            weights[gf] += 1.0;
            let mut cnt = 0.0f32;
            for s_idx in 0..n_local {
                let v = segs[[c, f, s_idx]];
                cnt += v;
                let k = hard[[c, s_idx]];
                if k >= 0 {
                    act[[gf, k as usize]] += v;
                }
            }
            spk_cnt_sum[gf] += cnt;
        }
    }

    let mut active_frame = vec![false; total_frames];
    for f in 0..total_frames {
        if weights[f] > 0.0 {
            active_frame[f] = (spk_cnt_sum[f] / weights[f]).round() >= 1.0;
            for k in 0..n_clusters {
                act[[f, k]] /= weights[f];
            }
        }
    }

    // Diarisation exclusive (une voix dominante par trame) avec lissage temporel :
    // correspond au rattachement mot à mot de Whisper dans `native::group`.
    let mut winner_track: Vec<Option<usize>> = vec![None; total_frames];
    let mut prev: Option<usize> = None;
    for f in 0..total_frames {
        if !active_frame[f] {
            prev = None;
            continue;
        }
        let best = (0..n_clusters).max_by(|&a, &b| act[[f, a]].total_cmp(&act[[f, b]])).unwrap();
        let chosen = match prev {
            Some(p) if act[[f, p]] > 0.0 && act[[f, best]] - act[[f, p]] <= SMOOTH_EPSILON => p,
            _ => best,
        };
        if act[[f, chosen]] > 0.0 {
            winner_track[f] = Some(chosen);
            prev = Some(chosen);
        }
    }

    let mut turns: Vec<Turn> = Vec::new();
    let mut f = 0;
    while f < total_frames {
        let Some(k) = winner_track[f] else {
            f += 1;
            continue;
        };
        let sf = f;
        while f < total_frames && winner_track[f] == Some(k) {
            f += 1;
        }
        let start = sf as f64 * FRAME_STEP;
        let end = (f - 1) as f64 * FRAME_STEP + FRAME_DUR;
        if end - start < MIN_TURN_S {
            continue;
        }
        let speaker = format!("spk{k}");
        match turns.last_mut() {
            Some(last) if last.speaker == speaker && start - last.end <= MERGE_GAP_S => {
                last.end = last.end.max(end);
            }
            _ => turns.push(Turn { start, end, speaker }),
        }
    }
    turns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_goes_to_the_speaker_talking() {
        let t = |s, e, k: &str| Turn { start: s, end: e, speaker: k.into() };
        let turns = vec![t(0.0, 20.0, "a"), t(5.0, 6.0, "b"), t(25.0, 30.0, "b")];
        assert_eq!(speaker_at(&turns, 2.0).as_deref(), Some("a"));
        // Brève intervention au milieu d'un long tour.
        assert_eq!(speaker_at(&turns, 5.5).as_deref(), Some("b"));
        // Dans un silence : le tour le plus proche.
        assert_eq!(speaker_at(&turns, 21.0).as_deref(), Some("a"));
        assert_eq!(speaker_at(&turns, 24.0).as_deref(), Some("b"));
        assert_eq!(speaker_at(&[], 1.0), None);
    }

    #[test]
    fn active_only_cmn_is_invariant_to_digital_silence() {
        // Même signal sinusoïdal seul (2 s) vs entouré de 8 s de silence numérique exact.
        let speech: Vec<f32> = (0..32_000).map(|i| 0.2 * (i as f32 * 0.17).sin() + 0.1 * (i as f32 * 0.43).cos()).collect();
        let mut padded = vec![0.0f32; WINDOW_SAMPLES];
        padded[16_000..48_000].copy_from_slice(&speech);

        let fb = fbank();
        let a = Fbank::subtract_mean(fb.compute_raw(&speech));
        let full = fb.compute_raw(&padded);
        // Trames internes au bloc de parole (loin des bords de fenêtre 400 échantillons).
        let b = Fbank::subtract_mean(full.slice(s![105..295, ..]).to_owned());
        let a_inner = Fbank::subtract_mean(a.slice(s![5..195, ..]).to_owned());
        let max_diff = a_inner.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        assert!(max_diff < 1e-4, "CMN actif doit ignorer le silence environnant (diff={max_diff})");
    }

    #[test]
    fn ahc_separates_two_voices_and_reassigns_outliers() {
        // 20 empreintes autour de (1, 0, 0), 20 autour de (0, 1, 0), 2 isolées proches du premier.
        let mut data = Array2::<f32>::zeros((42, 3));
        for i in 0..20 {
            data[[i, 0]] = 1.0;
            data[[i, 1]] = (i as f32 - 10.0) * 0.01;
        }
        for i in 20..40 {
            data[[i, 1]] = 1.0;
            data[[i, 0]] = (i as f32 - 30.0) * 0.01;
        }
        data[[40, 0]] = 0.6;
        data[[40, 2]] = 0.8;
        data[[41, 0]] = 0.55;
        data[[41, 2]] = 0.83;

        let cents = cluster_embeddings(&data, &dendrogram(&data), 0.70, 12, None);
        assert_eq!(cents.nrows(), 2, "les 2 valeurs isolées sont rattachées sans créer un 3e groupe");

        let forced1 = cluster_embeddings(&data, &dendrogram(&data), 0.70, 12, Some(1));
        assert_eq!(forced1.nrows(), 1);
    }

    #[test]
    fn total_is_split_between_tracks() {
        // Micro : 2 voix détectées, la fusion suivante est proche (0,3). Appli : 2 voix bien
        // séparées (fusion suivante à 1,2).
        let mic = (10, 2, vec![0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.2, 0.3]);
        let app = (10, 2, vec![0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.5, 1.2]);
        assert_eq!(distribute(&[mic.clone(), app.clone()], 4), vec![2, 2]);
        // 3 au total : les deux voix les plus proches (micro) fusionnent.
        assert_eq!(distribute(&[mic.clone(), app.clone()], 3), vec![1, 2]);
        // Jamais moins d'une voix par piste parlée, aucune pour une piste muette.
        assert_eq!(distribute(&[mic.clone(), app.clone(), (0, 0, vec![])], 1), vec![1, 1, 0]);
        // 5 au total : le groupe le plus hétérogène (appli, 0,5) se sépare.
        assert_eq!(distribute(&[mic, app], 5), vec![2, 3]);
    }

    #[test]
    fn constrained_assignment_avoids_duplicate_clusters() {
        let mut scores = Array2::<f32>::zeros((3, 2));
        scores[[0, 0]] = 0.95;
        scores[[0, 1]] = 0.90;
        scores[[1, 0]] = 0.85;
        scores[[1, 1]] = 0.10;
        let a = constrained_assign(&scores, &[0, 1]);
        assert_eq!(a, vec![(0, 1), (1, 0)]);
    }
}
