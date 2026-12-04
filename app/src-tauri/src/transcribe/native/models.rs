//! Catalogue des modèles Whisper (format ggml de whisper.cpp), recommandation selon le
//! matériel, et téléchargement au premier usage. La VAD Silero (630 Ko) est livrée avec
//! l'application ; les modèles de diarisation (segmentation + empreintes, ~35 Mo) sont
//! téléchargés automatiquement au premier usage.

use super::hardware::Hardware;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/";

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    /// `[fr, en, es, de]`, voir `label()` et `description()`.
    #[serde(skip)]
    pub labels: [&'static str; 4],
    #[serde(skip)]
    pub descriptions: [&'static str; 4],
    pub file: &'static str,
    pub size_mb: u64,
    /// Mémoire vidéo conseillée pour l'exécuter confortablement sur GPU.
    pub vram_mb: u64,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo {
        id: "large-v3",
        labels: ["Large v3"; 4],
        descriptions: ["Qualité maximale (modèle complet)", "Best quality (full model)", "Máxima calidad (modelo completo)", "Höchste Qualität (volles Modell)"],
        file: "ggml-large-v3.bin",
        size_mb: 2952,
        vram_mb: 5000,
    },
    ModelInfo {
        id: "large-v3-q5",
        labels: ["Large v3 (compressé)", "Large v3 (compressed)", "Large v3 (comprimido)", "Large v3 (komprimiert)"],
        descriptions: ["Quasi la même qualité, 3× plus léger", "Nearly the same quality, 3× smaller", "Casi la misma calidad, 3× más ligero", "Fast gleiche Qualität, 3× kleiner"],
        file: "ggml-large-v3-q5_0.bin",
        size_mb: 1031,
        vram_mb: 2500,
    },
    ModelInfo {
        id: "large-v3-turbo-q5",
        labels: ["Large v3 Turbo"; 4],
        descriptions: ["Très rapide, très bonne qualité", "Very fast, very good quality", "Muy rápido, muy buena calidad", "Sehr schnell, sehr gute Qualität"],
        file: "ggml-large-v3-turbo-q5_0.bin",
        size_mb: 547,
        vram_mb: 1500,
    },
    ModelInfo {
        id: "small-q5",
        labels: ["Small"; 4],
        descriptions: ["Pour les petites configurations", "For low-end machines", "Para equipos modestos", "Für schwächere Rechner"],
        file: "ggml-small-q5_1.bin",
        size_mb: 181,
        vram_mb: 800,
    },
];

impl ModelInfo {
    pub fn label(&self) -> &'static str {
        crate::l10n::lang().pick(self.labels)
    }
    pub fn description(&self) -> &'static str {
        crate::l10n::lang().pick(self.descriptions)
    }
}

pub fn get(id: &str) -> Option<&'static ModelInfo> {
    MODELS.iter().find(|m| m.id == id)
}

/// Choisit le meilleur modèle exploitable par cette machine.
pub fn recommend(hw: &Hardware) -> &'static ModelInfo {
    // GPU : Turbo partout. Large v3 transcrit 3 à 5 fois plus lentement (32 couches de décodage
    // contre 4) pour une qualité très proche en français et en anglais ; il reste au choix.
    let id = match (hw.gpu_usable(), hw.best_gpu()) {
        (true, Some(_)) => "large-v3-turbo-q5",
        // Processeur seul : Turbo reste raisonnable sur un CPU récent, sinon Small.
        _ if hw.threads >= 8 && hw.ram_mb >= 8000 => "large-v3-turbo-q5",
        _ => "small-q5",
    };
    get(id).unwrap()
}

/// Explique en une phrase pourquoi ce modèle est recommandé.
pub fn reason(hw: &Hardware) -> String {
    match (hw.gpu_usable(), hw.best_gpu()) {
        (true, Some(g)) if g.integrated => {
            let n = &g.name;
            tr!("GPU intégré {n} : modèle rapide", "Integrated GPU {n}: fast model", "GPU integrada {n}: modelo rápido", "Integrierte GPU {n}: schnelles Modell")
        },
        (true, Some(g)) => {
            let (n, gb) = (&g.name, (g.vram_mb + 512) / 1024);
            tr!("{n} ({gb} Go) : accélération GPU", "{n} ({gb} GB): GPU acceleration", "{n} ({gb} GB): aceleración por GPU", "{n} ({gb} GB): GPU-Beschleunigung")
        },
        (false, Some(_)) if !hw.gpu_build => {
            let c = hw.threads;
            tr!("{c} cœurs CPU (accélération GPU absente de cette version)", "{c} CPU cores (this build has no GPU acceleration)", "{c} núcleos de CPU (esta versión no tiene aceleración por GPU)", "{c} CPU-Kerne (diese Version hat keine GPU-Beschleunigung)")
        },
        _ => {
            let c = hw.threads;
            tr!("{c} cœurs CPU, pas de GPU compatible", "{c} CPU cores, no compatible GPU", "{c} núcleos de CPU, sin GPU compatible", "{c} CPU-Kerne, keine kompatible GPU")
        },
    }
}

// ------------------------------------------------------------------ emplacements

static MODELS_DIR: OnceLock<PathBuf> = OnceLock::new();
static RESOURCES_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn init_dirs(models: PathBuf, resources: PathBuf) {
    let _ = MODELS_DIR.set(models);
    let _ = RESOURCES_DIR.set(resources);
}

pub fn models_dir() -> PathBuf {
    MODELS_DIR.get().cloned().unwrap_or_else(|| PathBuf::from("models"))
}

/// Emplacement du modèle téléchargé (dossier de données de l'utilisateur).
fn download_path(m: &ModelInfo) -> PathBuf {
    models_dir().join(m.file)
}

/// Fichier à charger : le modèle téléchargé, sinon celui livré par l'installeur hors ligne.
pub fn path_of(m: &ModelInfo) -> PathBuf {
    let p = download_path(m);
    if p.is_file() {
        return p;
    }
    bundled(m.file).unwrap_or(p)
}

pub fn installed(m: &ModelInfo) -> bool {
    path_of(m).is_file()
}

/// Modèle fourni avec l'application (Silero VAD).
pub fn bundled(file: &str) -> Result<PathBuf, String> {
    resource("models", file)
        .ok_or_else(|| tr!("Modèle intégré introuvable : {file}", "Bundled model not found: {file}", "Modelo integrado no encontrado: {file}", "Mitgeliefertes Modell nicht gefunden: {file}"))
}

// ------------------------------------------------------------------ diarisation à la demande

pub struct DiarAsset {
    pub file: &'static str,
    pub url: &'static str,
    pub size_bytes: u64,
}

/// Modèles ONNX de diarisation (segmentation pyannote community-1 + empreintes 3D-Speaker CAM++),
/// téléchargés à la demande dans `<models_dir>/diarize/`.
pub const DIAR_ASSETS: &[DiarAsset] = &[
    DiarAsset {
        file: "segmentation-community-1.onnx",
        url: "https://huggingface.co/altunenes/speaker-diarization-community-1-onnx/resolve/e2e09da94ae093a56cd5a60a09b138ae3da1959c/segmentation-community-1.onnx",
        size_bytes: 5_916_375,
    },
    DiarAsset {
        file: "campplus-voxceleb.onnx",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx",
        size_bytes: 29_596_979,
    },
];

pub fn diarization_dir() -> PathBuf {
    models_dir().join("diarize")
}

/// Emplacement d'un modèle de diarisation : téléchargé, sinon fourni dans `resources/models/`.
pub fn diarization_path(file: &str) -> Result<PathBuf, String> {
    let p = diarization_dir().join(file);
    if p.is_file() {
        return Ok(p);
    }
    resource("models", file).ok_or_else(|| {
        tr!(
            "Modèle de séparation des voix introuvable : {file}",
            "Speaker separation model not found: {file}",
            "Modelo de separación de voces no encontrado: {file}",
            "Sprechertrennungsmodell nicht gefunden: {file}"
        )
    })
}

pub fn diarization_installed() -> bool {
    DIAR_ASSETS.iter().all(|a| diarization_path(a.file).is_ok())
}

/// Télécharge les modèles de diarisation manquants (écriture atomique `.part`, essais multiples).
pub async fn ensure_diarization(progress: impl Fn(u64, u64)) -> Result<(), String> {
    let missing: Vec<&DiarAsset> = DIAR_ASSETS.iter().filter(|a| diarization_path(a.file).is_err()).collect();
    if missing.is_empty() {
        return Ok(());
    }
    let dir = diarization_dir();
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let total_all: u64 = missing.iter().map(|a| a.size_bytes).sum();
    let mut done_before = 0u64;

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .user_agent("Vocailo")
        .build()
        .map_err(|e| e.to_string())?;

    for asset in missing {
        let dest = dir.join(asset.file);
        let part = dir.join(format!("{}.part", asset.file));
        let mut attempt = 0;
        let mut resp = loop {
            attempt += 1;
            match client.get(asset.url).send().await {
                Ok(r) => break r,
                Err(e) if attempt < 4 => {
                    eprintln!("téléchargement {}, essai {attempt} : {}", asset.file, error_chain(&e));
                    tokio::time::sleep(std::time::Duration::from_millis(800 * attempt)).await;
                }
                Err(e) => return Err(error_chain(&e)),
            }
        };
        if !resp.status().is_success() {
            return Err(format!("{} : HTTP {}", asset.file, resp.status()));
        }
        let expected = resp.content_length().unwrap_or(asset.size_bytes);
        use tokio::io::AsyncWriteExt;
        let mut f = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
        let mut received = 0u64;
        let mut last = std::time::Instant::now();
        let res: Result<(), String> = async {
            while let Some(chunk) = resp.chunk().await.map_err(|e| {
                let e = error_chain(&e);
                tr!("connexion interrompue : {e}", "connection lost: {e}", "conexión interrumpida: {e}", "Verbindung unterbrochen: {e}")
            })? {
                f.write_all(&chunk).await.map_err(|e| e.to_string())?;
                received += chunk.len() as u64;
                if last.elapsed().as_millis() > 200 {
                    last = std::time::Instant::now();
                    progress((done_before + received).min(total_all), total_all);
                }
            }
            f.flush().await.map_err(|e| e.to_string())?;
            Ok(())
        }
        .await;
        drop(f);
        if let Err(e) = res {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(e);
        }
        if received < expected {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(tr!(
                "Téléchargement incomplet, réessayez.",
                "Incomplete download, please try again.",
                "Descarga incompleta, inténtalo de nuevo.",
                "Download unvollständig, bitte erneut versuchen."
            ));
        }
        tokio::fs::rename(&part, &dest).await.map_err(|e| e.to_string())?;
        done_before += asset.size_bytes;
        progress(done_before.min(total_all), total_all);
    }
    Ok(())
}

/// Fichier livré dans `resources/<sub>/` (installé ou, en développement, celui du dépôt).
pub fn resource(sub: &str, file: &str) -> Option<PathBuf> {
    let candidates = [
        RESOURCES_DIR.get().map(|d| d.join("resources").join(sub).join(file)),
        RESOURCES_DIR.get().map(|d| d.join(sub).join(file)),
        // Mode développement : fichiers du dépôt.
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources").join(sub).join(file)),
    ];
    candidates.into_iter().flatten().find(|p| p.is_file())
}

/// Extrait de référence du benchmark : lecture LibriVox de « From Rose Petals to Rose Oil »
/// (anglais, 31 s, domaine public).
pub fn bench_sample() -> Option<PathBuf> {
    resource("bench", "sample.mp3")
}

// ------------------------------------------------------------------ téléchargement

static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn cancel_download() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Télécharge un modèle dans un fichier .part puis le renomme (jamais de fichier tronqué).
/// Message d'erreur avec ses causes (« error sending request » seul ne dit rien), sans l'URL.
fn error_chain(e: &reqwest::Error) -> String {
    let mut out = e.to_string();
    if let Some(u) = e.url() {
        out = out.replace(&format!(" ({u})"), "").replace(&format!(" for url ({u})"), "");
    }
    let mut src = std::error::Error::source(e);
    while let Some(s) = src {
        out.push_str(&format!(" : {s}"));
        src = s.source();
    }
    out
}

pub async fn download(m: &ModelInfo, progress: impl Fn(u64, u64)) -> Result<PathBuf, String> {
    CANCEL.store(false, Ordering::SeqCst);
    let dest = download_path(m);
    let dir = dest.parent().unwrap().to_path_buf();
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let part = dir.join(format!("{}.part", m.file));

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .user_agent("Vocailo")
        .build()
        .map_err(|e| e.to_string())?;
    // La première requête échoue parfois (connexion TLS, redirection vers le CDN) alors que la
    // suivante passe : quelques essais avant d'abandonner.
    let url = format!("{BASE_URL}{}", m.file);
    let mut attempt = 0;
    let mut resp = loop {
        attempt += 1;
        match client.get(&url).send().await {
            Ok(r) => break r,
            Err(e) if attempt < 4 && !CANCEL.load(Ordering::SeqCst) => {
                eprintln!("téléchargement, essai {attempt} : {}", error_chain(&e));
                tokio::time::sleep(std::time::Duration::from_millis(800 * attempt)).await;
            }
            // Le préfixe « Téléchargement impossible » est ajouté par l'interface.
            Err(e) => return Err(error_chain(&e)),
        }
    };
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(m.size_mb * 1024 * 1024);

    use tokio::io::AsyncWriteExt;
    let mut f = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
    let mut received = 0u64;
    let mut last = std::time::Instant::now();
    let res: Result<(), String> = async {
        while let Some(chunk) = resp.chunk().await.map_err(|e| {
            let e = error_chain(&e);
            tr!("connexion interrompue : {e}", "connection lost: {e}", "conexión interrumpida: {e}", "Verbindung unterbrochen: {e}")
        })? {
            if CANCEL.load(Ordering::SeqCst) {
                // Code stable, traduit par l'interface.
                return Err("cancelled".into());
            }
            f.write_all(&chunk).await.map_err(|e| e.to_string())?;
            received += chunk.len() as u64;
            if last.elapsed().as_millis() > 200 {
                last = std::time::Instant::now();
                progress(received, total);
            }
        }
        f.flush().await.map_err(|e| e.to_string())?;
        Ok(())
    }
    .await;
    drop(f);
    if let Err(e) = res {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(e);
    }
    if received < total {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(tr!("Téléchargement incomplet, réessayez.", "Incomplete download, please try again.", "Descarga incompleta, inténtalo de nuevo.", "Download unvollständig, bitte erneut versuchen."));
    }
    tokio::fs::rename(&part, &dest).await.map_err(|e| e.to_string())?;
    progress(total, total);
    Ok(dest)
}

/// Supprime le modèle téléchargé. Celui de l'installeur hors ligne reste en place.
pub fn delete(m: &ModelInfo) -> Result<(), String> {
    let p = download_path(m);
    if p.exists() {
        std::fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Supprime les téléchargements interrompus (ex. fermeture de l'appli).
pub fn cleanup_partial(dir: &Path) {
    for d in [dir.to_path_buf(), dir.join("diarize")] {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                if e.path().extension().is_some_and(|x| x == "part") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
}
