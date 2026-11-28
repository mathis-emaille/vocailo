# Architecture

## Vue d'ensemble

```
React (app/src)  --invoke-->  commandes Tauri (lib.rs)  -->  recorder / finalize / transcribe
                 <--events--  émis par les tâches de fond
```

- Le frontend n'accède jamais au disque directement : tout passe par les commandes de `lib.rs`,
  exposées côté TS dans `app/src/api.ts` (un appel = une commande).
- Le son des MP3 est lu par le webview via `convertFileSrc` (protocole `asset`, portée `**`).

## État global (`AppState`, `lib.rs`)

| Champ | Rôle |
|---|---|
| `icons` | `app_icon(exe)` : icône de l'exécutable (Windows, `SHDefExtractIconW` 64 px) en data URL PNG. Cache disque `icons\<exe>.png` réextrait après 7 jours, pour afficher l'icône d'une appli fermée. `TrackMeta.exe` relie une piste à son appli |
| `settings` | Réglages en mémoire, sauvegardés dans `%APPDATA%\com.vocailo.app\settings.json`. Clés API et jeton serveur chiffrés par DPAPI (`dpapi:<hex>`, lisibles seulement par le même compte Windows) ; une ancienne valeur en clair est relue puis chiffrée au prochain enregistrement |
| `recording` | Enregistrement actif (`ActiveRecording`), un seul à la fois |
| `busy` | Sessions en cours de finalisation ou de transcription (évite les doublons) |
| `downloading` | Modèle Whisper en cours de téléchargement |

## Commandes

Toutes les commandes synchrones sont déclarées `#[tauri::command(async)]` : sans cela, elles
s'exécutent sur le thread de la fenêtre et la figent. Les traitements longs partent dans un thread
ou une tâche tokio et répondent par événements.

Ajouter une commande : la fonction dans `lib.rs`, son nom dans `generate_handler!`, son appel typé
dans `api.ts`, et la ligne correspondante ci-dessous si elle émet des événements.

## Événements (Rust vers React)

| Événement | Charge utile | Émis par |
|---|---|---|
| `sessions-changed` | aucune | fin de finalisation, récupération, suppression |
| `finalize-progress` | `{ id, progress }` | encodage MP3 après l'arrêt |
| `transcribe-progress` | `{ id, progress, stage }` | transcription |
| `transcribe-done` / `transcribe-error` | `{ id }` / `{ id, error }` | transcription |
| `model-download` | `{ id, received, total }` puis `{ done }` ou `{ error }` | téléchargement d'un modèle |
| `app-error` | `{ id, error }` | erreurs de tâches de fond |

Écoute côté React : `App.tsx` (sessions, jobs, toasts), `localEngine.ts` (téléchargements).

## Données sur disque

| Emplacement | Contenu |
|---|---|
| `Documents\Vocailo\<date>\` (réglable) | Une session : `session.json`, WAV puis MP3 par piste, `mix.mp3`, `transcript.json`, `transcript.md`, cache de forme d'onde `*.peaks<N>.json` |
| `%APPDATA%\com.vocailo.app\` | `settings.json`, `models\` (modèles Whisper téléchargés), `icons\` (icônes d'applis en cache) |
| Ressources de l'app | Modèles ONNX livrés (VAD, segmentation, empreintes) |

`session.json` est réécrit à chaque changement d'état (`recording`, `finalizing`, `ready`, `failed`).
Une session restée en `recording` sans capture active au démarrage est marquée `interrupted` et
récupérable.
