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
| `icons` | `app_icon(exe)` : icône de l'application (Windows : `SHDefExtractIconW`, macOS : `NSWorkspace iconForFile:`, 64 px) en data URL PNG. Cache disque `icons/<exe>.png` réextrait après 7 jours, pour afficher l'icône d'une appli fermée. `TrackMeta.exe` relie une piste à son appli |
| `settings` | Réglages en mémoire, sauvegardés dans `%APPDATA%\com.vocailo.app\settings.json`. Clés API et jeton serveur chiffrés par DPAPI (`dpapi:<hex>`, lisibles seulement par le même compte Windows) ; une ancienne valeur en clair est relue puis chiffrée au prochain enregistrement |
| `recording` | Enregistrement actif (`ActiveRecording`), un seul à la fois |
| `busy` | Sessions en cours de finalisation ou de transcription (évite les doublons) |
| `downloading` | Modèle Whisper en cours de téléchargement |
| `Dictation` (état séparé, `dictation/mod.rs`) | Dictée : file de commandes des raccourcis, dictée en écoute, dictées en transcription |

## Langue du backend (`l10n.rs`)

- `Lang` (fr, en, es, de) lue depuis `Settings.language`. Vide ou inconnue : anglais.
- Langue courante globale (`AtomicU8`), mise à jour au démarrage et par `save_settings`.
- `tr!("fr", "en", "es", "de")` traduit un message (captures `{x}` autorisées). `lang().pick([..])`
  choisit une valeur.
- Traduits : erreurs affichées, avertissements d'enregistrement, nom des pistes, étapes de
  `transcribe-progress`, libellés des modèles locaux, `reason`, Markdown. Le texte technique
  d'origine (`e.to_string()`) reste tel quel.
- `user_name` vide par défaut : `l10n::user_name()` le remplace par Moi, Me, Yo ou Ich.
- Annulation d'un téléchargement de modèle : erreur au code stable `cancelled`, traduite par l'interface.

## Lancement au démarrage (`autostart.rs`)

- Réglage `autostart`, activé par défaut (aussi pour les réglages existants : champ absent = vrai).
  Interrupteur en tête du panneau Général des Réglages.
- Windows : valeur `Vocailo` sous `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
  (`"<exe>" --autostart`), retirée à la désinstallation (`src-tauri/installer.nsh`).
- macOS : LaunchAgent `~/Library/LaunchAgents/com.vocailo.app.plist` (`RunAtLoad = true`).
- Écrit ou retiré au lancement et à chaque `save_settings` : suit l'exe s'il change de place,
  et se rétablit après une mise à jour. Jamais en build de développement (`debug_assertions`).
- Lancée avec `--autostart`, la fenêtre démarre réduite : pas de zone de notification, la fermer
  quitte l'app et coupe la dictée.

## Statistiques d'usage (`telemetry.rs`)

- Activées par défaut, désactivables (réglage `telemetry`). Interrupteur dans Réglages, ⓘ qui dit ce qui part.
- Corps envoyé : `{"app": "vocailo", "id", "version", "lang"}`. `id` = `install_id`, UUID v4
  aléatoire créé au premier chargement des réglages. `save_settings` garde toujours la valeur du
  backend : l'interface ne peut pas la changer.
- Une tâche de fond envoie un `POST /ping` 20 s après le lancement, puis toutes les 12 h, si le
  réglage est actif. Délai de 10 s, erreurs ignorées : ne doit jamais gêner l'app.
- Le serveur (Worker Cloudflare + D1) et le tableau de bord sont privés, hors de ce dépôt. Une ligne
  par app, installation et jour, aucune IP conservée.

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
| `dictation` | `{ phase, mode, elapsed, level, text, error }` | dictée : état de l'overlay (`docs/dictation.md`) |
| `dictation-history` | aucune | historique de dictée modifié |
| `dictation-shortcuts` | `["hold" \| "toggle"]` | raccourcis refusés par le système après réenregistrement |

Écoute côté React : `App.tsx` (sessions, jobs, toasts), `localEngine.ts` (téléchargements).

## Données sur disque

| Emplacement | Contenu |
|---|---|
| `Documents\Vocailo\<date>\` (réglable) | Une session, voir ci-dessous |
| `%APPDATA%\com.vocailo.app\` | `settings.json`, `models\` (modèles Whisper et diarisation `diarize\` téléchargés), `stats.json` (performances du moteur local), `icons\` (icônes d'applis en cache), `dictation\` (historique de dictée) |
| Ressources de l'app | Silero VAD (`silero_vad.onnx`, 630 Ko) ; modèles Whisper + diarisation ajoutés seulement dans l'installeur hors ligne |

Structure d'une session (`session.rs`) :

```text
<date>/
  transcript.md          transcription finale
  mix.mp3                mélange de toutes les pistes
  <source>/<source>.mp3  un dossier par source (WAV pendant l'enregistrement)
  .vocailo/              interne : session.json, transcript.json, cache *.peaks<N>.json
```

- Nom du dossier de source : `session::slug(label)`. Minuscules, accents retirés, tout le reste en
  `-`, 24 caractères max. Vide ou réservé Windows (`con`, `nul`, `com1`...) : `source<N>`.
  Doublon : suffixe `-2`, `-3`.
- `TrackMeta.wav` et `.mp3` sont relatifs au dossier de session, séparateur `/`.
- Anciennes sessions (tout à la racine) : `session.json` et `transcript.json` sont lus à la racine
  en repli (`find_sys_file`), puis déplacés dans `.vocailo/` à la prochaine écriture
  (`write_sys_file`). Leurs MP3 restent à la racine.

`session.json` est réécrit à chaque changement d'état (`recording`, `finalizing`, `ready`, `failed`).
Une session restée en `recording` sans capture active au démarrage est marquée `interrupted` et
récupérable.
