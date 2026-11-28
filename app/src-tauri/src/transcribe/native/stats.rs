//! Mesures de performance du moteur local : temps de chargement des modèles, temps de
//! transcription par étape (modèle déjà chargé), résultats de benchmark.
//! Stockées dans `stats.json` (dossier de données de l'app), à côté de `models/`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// Historique gardé par type d'entrée : au-delà, les plus anciennes sont oubliées.
const MAX_RUNS: usize = 300;
const MAX_LOADS: usize = 100;

/// Temps passé dans chaque étape d'une transcription, hors chargement du modèle.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Stages {
    /// Décodage MP3 vers PCM 16 kHz (0 pour la dictée, déjà en mémoire).
    pub decode_ms: u64,
    /// Diarisation ou détection de parole.
    pub regions_ms: u64,
    /// Inférence Whisper.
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

/// Mesure d'une transcription locale, renvoyée par `native::transcribe*`.
#[derive(Debug, Clone, Default)]
pub struct Timing {
    pub model: &'static str,
    pub gpu: bool,
    pub audio_s: f64,
    /// Parole retenue (régions envoyées à Whisper).
    pub speech_s: f64,
    pub words: u32,
    pub stages: Stages,
    /// Chargement du modèle fait pendant cette transcription (démarrage à froid).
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
    /// Dictée : temps entre la fin de l'écoute et le texte prêt (attente et chargement compris).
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
    /// Clé de l'audio : `sample` (extrait livré), `session:<id>` ou `dictation:<id>`.
    pub source: String,
    /// Nom lisible de la source (titre de session, début de la dictée).
    #[serde(default)]
    pub source_label: String,
    pub load_ms: u64,
    /// Passe de chauffe faite avant la mesure (premier passage du modèle).
    #[serde(default)]
    pub warmup_ms: u64,
    pub audio_s: f64,
    pub words: u32,
    pub stages: Stages,
    /// Texte produit, pour juger la qualité d'un modèle à l'autre.
    pub text: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    runs: Vec<Run>,
    #[serde(default)]
    loads: Vec<Load>,
    /// Dernier benchmark par (modèle, GPU, source).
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
        // Anciennes clés : premier extrait (11 s, remplacé) et sessions repérées par leur titre.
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

/// Moyennes sur un ensemble de transcriptions.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Agg {
    pub runs: u32,
    pub audio_s: f64,
    pub words: u32,
    /// Somme des temps par étape.
    pub stages: Stages,
    /// Secondes d'audio traitées par seconde de calcul (x temps réel).
    pub speed: f64,
    /// Mots produits par seconde de calcul.
    pub words_per_s: f64,
    /// Dictée : latence moyenne fin de parole vers texte prêt.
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
    /// Temps moyen de chargement (ms).
    pub load_ms: Option<u64>,
    pub session: Option<Agg>,
    pub dictation: Option<Agg>,
    pub benches: Vec<Bench>,
}

/// Statistiques par (modèle, GPU), triées par modèle.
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

/// Nombre de mots d'un texte (séparés par des espaces). Langues sans espaces : un mot par
/// caractère CJK, pour garder une mesure comparable.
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
