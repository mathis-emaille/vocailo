//! Local engine performance, stored in `stats.json` next to `models/`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// History kept per entry type; older entries are dropped.
const MAX_RUNS: usize = 300;
const MAX_LOADS: usize = 100;

/// Excludes model loading.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Stages {
    /// MP3 to 16 kHz PCM (0 for dictation, already in memory).
    pub decode_ms: u64,
    /// Diarization or speech detection.
    pub regions_ms: u64,
    pub whisper_ms: u64,
}

impl Stages {
    pub fn total_ms(&self) -> u64 {
        self.decode_ms + self.regions_ms + self.whisper_ms
    }
    pub fn add(&mut self, o: &Stages) {
        self.decode_ms += o.decode_ms;
        self.regions_ms += o.regions_ms;
        self.whisper_ms += o.whisper_ms;
    }
}

#[derive(Debug, Clone, Default)]
pub struct Timing {
    pub model: &'static str,
    pub gpu: bool,
    pub audio_s: f64,
    /// Speech sent to Whisper.
    pub speech_s: f64,
    pub words: u32,
    pub stages: Stages,
    /// Set when the model was loaded during this transcription (cold start).
    pub load_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Session,
    Dictation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub at: String,
    pub model: String,
    pub gpu: bool,
    pub kind: Kind,
    pub audio_s: f64,
    pub speech_s: f64,
    pub words: u32,
    pub stages: Stages,
    /// Dictation: end of listening to text ready, including waiting and loading.
    #[serde(default)]
    pub latency_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Load {
    pub at: String,
    pub model: String,
    pub gpu: bool,
    pub ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bench {
    pub at: String,
    pub model: String,
    pub gpu: bool,
    /// `sample` (bundled clip), `session:<id>` or `dictation:<id>`.
    pub source: String,
    #[serde(default)]
    pub source_label: String,
    pub load_ms: u64,
    #[serde(default)]
    pub warmup_ms: u64,
    pub audio_s: f64,
    pub words: u32,
    pub stages: Stages,
    /// Kept to compare quality across models.
    pub text: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    runs: Vec<Run>,
    #[serde(default)]
    loads: Vec<Load>,
    /// Latest benchmark per (model, GPU, source).
    #[serde(default)]
    benches: Vec<Bench>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn path() -> PathBuf {
    let models = super::models::models_dir();
    models.parent().map(|p| p.join("stats.json")).unwrap_or_else(|| PathBuf::from("stats.json"))
}

fn with<T>(f: impl FnOnce(&mut Store) -> T, save: bool) -> T {
    let mut g = STORE.lock().unwrap();
    let st = g.get_or_insert_with(|| {
        let mut st: Store = std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // Drop obsolete entries: the old 11 s sample and sessions keyed by title.
        st.benches.retain(|b| (b.source == "sample" && b.audio_s > 20.0) || b.source.contains(':'));
        st
    });
    let out = f(st);
    if save {
        if let Ok(json) = serde_json::to_string(st) {
            if let Err(e) = std::fs::write(path(), json) {
                eprintln!("stats : écriture impossible ({e})");
            }
        }
    }
    out
}

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

fn trim<T>(v: &mut Vec<T>, max: usize) {
    if v.len() > max {
        v.drain(..v.len() - max);
    }
}

pub fn record_load(model: &str, gpu: bool, ms: u64) {
    with(
        |s| {
            s.loads.push(Load { at: now(), model: model.into(), gpu, ms });
            trim(&mut s.loads, MAX_LOADS);
        },
        true,
    );
}

pub fn record_run(kind: Kind, t: &Timing, latency_ms: Option<u64>) {
    if t.audio_s <= 0.0 || t.model.is_empty() {
        return;
    }
    let run = Run { at: now(), model: t.model.into(), gpu: t.gpu, kind, audio_s: t.audio_s, speech_s: t.speech_s, words: t.words, stages: t.stages, latency_ms };
    with(
        |s| {
            s.runs.push(run);
            trim(&mut s.runs, MAX_RUNS);
        },
        true,
    );
}

pub fn record_bench(b: Bench) {
    with(
        |s| {
            s.benches.retain(|x| !(x.model == b.model && x.gpu == b.gpu && x.source == b.source));
            s.benches.push(b);
        },
        true,
    );
}

pub fn clear() {
    with(|s| *s = Store::default(), true);
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Agg {
    pub runs: u32,
    pub audio_s: f64,
    pub words: u32,
    /// Sum over runs.
    pub stages: Stages,
    /// Audio seconds per compute second (x real time).
    pub speed: f64,
    /// Per compute second.
    pub words_per_s: f64,
    /// Dictation: mean latency.
    pub latency_ms: Option<u64>,
}

fn agg<'a>(runs: impl Iterator<Item = &'a Run>) -> Option<Agg> {
    let mut a = Agg::default();
    let (mut lat_sum, mut lat_n) = (0u64, 0u64);
    for r in runs {
        a.runs += 1;
        a.audio_s += r.audio_s;
        a.words += r.words;
        a.stages.add(&r.stages);
        if let Some(l) = r.latency_ms {
            lat_sum += l;
            lat_n += 1;
        }
    }
    if a.runs == 0 {
        return None;
    }
    let secs = a.stages.total_ms().max(1) as f64 / 1000.0;
    a.speed = a.audio_s / secs;
    a.words_per_s = a.words as f64 / secs;
    a.latency_ms = (lat_n > 0).then(|| lat_sum / lat_n);
    Some(a)
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelStats {
    pub model: String,
    pub gpu: bool,
    pub loads: u32,
    /// Mean.
    pub load_ms: Option<u64>,
    pub session: Option<Agg>,
    pub dictation: Option<Agg>,
    pub benches: Vec<Bench>,
}

/// Per (model, GPU), sorted by model.
pub fn summary() -> Vec<ModelStats> {
    with(
        |s| {
            let mut keys: BTreeMap<(String, bool), ()> = BTreeMap::new();
            for k in s.runs.iter().map(|r| (r.model.clone(), r.gpu)).chain(s.loads.iter().map(|l| (l.model.clone(), l.gpu))).chain(s.benches.iter().map(|b| (b.model.clone(), b.gpu))) {
                keys.insert(k, ());
            }
            keys.into_keys()
                .map(|(model, gpu)| {
                    let loads: Vec<u64> = s.loads.iter().filter(|l| l.model == model && l.gpu == gpu).map(|l| l.ms).collect();
                    let runs = || s.runs.iter().filter(|r| r.model == model && r.gpu == gpu);
                    ModelStats {
                        loads: loads.len() as u32,
                        load_ms: (!loads.is_empty()).then(|| loads.iter().sum::<u64>() / loads.len() as u64),
                        session: agg(runs().filter(|r| r.kind == Kind::Session)),
                        dictation: agg(runs().filter(|r| r.kind == Kind::Dictation)),
                        benches: s.benches.iter().filter(|b| b.model == model && b.gpu == gpu).cloned().collect(),
                        model,
                        gpu,
                    }
                })
                .collect()
        },
        false,
    )
}

/// Counts each CJK character as a word, to stay comparable for languages without spaces.
pub fn count_words(text: &str) -> u32 {
    text.split_whitespace()
        .map(|w| {
            let cjk = w.chars().filter(|c| matches!(*c as u32, 0x3040..=0x30FF | 0x3400..=0x9FFF | 0xAC00..=0xD7AF)).count();
            cjk.max(1) as u32
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(kind: Kind, audio: f64, words: u32, ms: u64) -> Run {
        Run { at: String::new(), model: "m".into(), gpu: false, kind, audio_s: audio, speech_s: audio, words, stages: Stages { decode_ms: 0, regions_ms: 0, whisper_ms: ms }, latency_ms: None }
    }

    #[test]
    fn agg_speed() {
        let r = [run(Kind::Session, 60.0, 100, 10_000), run(Kind::Session, 40.0, 50, 10_000)];
        let a = agg(r.iter()).unwrap();
        assert_eq!(a.runs, 2);
        assert!((a.speed - 5.0).abs() < 1e-9);
        assert!((a.words_per_s - 7.5).abs() < 1e-9);
        assert!(agg([].iter()).is_none());
    }

    #[test]
    fn words() {
        assert_eq!(count_words("Bonjour, ça va ?"), 4);
        assert_eq!(count_words("  "), 0);
        assert_eq!(count_words("你好世界"), 4);
    }
}
