---
paths:
  - "app/src-tauri/**"
---

# Travail sur le backend Rust

- Une commande synchrone se déclare `#[tauri::command(async)]` : sinon elle fige la fenêtre.
- Ajouter une commande : fonction dans `lib.rs`, nom dans `generate_handler!`, appel typé dans
  `app/src/api.ts`. Un nouvel événement va dans le tableau de `docs/architecture.md`.
- Traitement long (encodage, transcription, téléchargement) : thread ou tâche de fond, progression
  par événement, jamais dans la commande elle-même.
- Toujours lancer cargo depuis `app/src-tauri` (sinon `.cargo/config.toml` est ignoré).
- Erreur de build ou de lien : lire `docs/gotchas.md` avant de chercher.
- Après modification : `cargo check` et `cargo test --lib`, puis mettre à jour `docs/audio-capture.md`,
  `docs/transcription.md` ou `docs/architecture.md` selon la partie touchée.
