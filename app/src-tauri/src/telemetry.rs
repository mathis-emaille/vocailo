//! Petit ping d'usage, activé par défaut, désactivable (réglage `telemetry`).
//! Envoie seulement `app`, `id` (aléatoire, généré à l'installation), `version` et `lang`.
//! Un ping 20 s après le lancement, puis toutes les 12 h. Les erreurs sont ignorées.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const URL: &str = "https://youtube-music-desktop-telemetry.mathis-emaille.workers.dev/ping";
const APP: &str = "vocailo";

/// UUID v4 tiré de `RandomState` (aléatoire du système), sans dépendance.
pub fn new_install_id() -> String {
    let mut b = [0u8; 16];
    for chunk in b.chunks_mut(8) {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(std::process::id() as u64);
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            let s = app.state::<crate::AppState>().settings();
            if s.telemetry && !s.install_id.is_empty() {
                let lang = if s.language.is_empty() { "auto".to_string() } else { s.language.clone() };
                let body = serde_json::json!({
                    "app": APP, "id": s.install_id, "version": env!("CARGO_PKG_VERSION"), "lang": lang,
                });
                if let Ok(c) = reqwest::Client::builder().timeout(Duration::from_secs(10)).build() {
                    let _ = c.post(URL).json(&body).send().await;
                }
            }
            tokio::time::sleep(Duration::from_secs(12 * 3600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn install_id_is_uuid_v4() {
        let a = super::new_install_id();
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
        assert_ne!(a, super::new_install_id());
    }
}
