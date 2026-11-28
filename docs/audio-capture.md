# Capture et enregistrement

## Capture (`src-tauri/src/audio/`)

`audio/mod.rs` définit l'interface commune, `windows.rs` l'implémente, `unsupported.rs` sert de
bouche-trou pour les autres OS.

| Source | Technique WASAPI |
|---|---|
| Micro | Client de capture partagé |
| Tout le système | Loopback du périphérique de sortie par défaut |
| Une application | Process loopback (Windows 10 2004+) : le processus et ses enfants, donc Discord et ses sous-processus |

- Sortie de `capture_loop()` : blocs mono f32 à 48 kHz, horodatés.
- `list_apps()` ne liste que les processus ayant une session audio. Une application silencieuse peut
  donc ne pas apparaître : l'interface affiche les favoris absents en grisé.

## Enregistrement (`recorder.rs`)

Deux threads par piste :
1. **Capture** : envoie les blocs horodatés.
2. **Écriture** : WAV mono 16 bits 48 kHz, en-tête mis à jour chaque seconde. Un crash fait perdre
   au plus une seconde.

Synchronisation : le loopback ne livre rien quand l'application se tait. L'écrivain compare l'heure
d'arrivée de chaque bloc au nombre d'échantillons écrits et comble les trous de plus de 100 ms avec
du silence. Toutes les pistes restent alignées sur l'horloge de l'enregistrement.

Le niveau (VU-mètre) de chaque piste est exposé via `record_status`, interrogé toutes les 120 ms par
l'interface.

## Finalisation (`finalize.rs`)

À l'arrêt, ou lors d'une récupération après crash, en streaming pour ne pas charger des heures
d'audio en mémoire :
1. réparation des en-têtes WAV ;
2. un MP3 par piste (utilisé par la transcription) ;
3. `mix.mp3`, le mélange de toutes les pistes, au débit réglé (`mix_bitrate`) ;
4. suppression des WAV, sauf si `keep_wav`.

## Tester sans interface

`cargo run --example probe -- <dossier> [secondes]` (dans `src-tauri`) liste les sources, enregistre et finalise : utile pour
valider la capture après une modification de `audio/` ou `recorder.rs`.
