# Architecture

## Overview

```
React (app/src)  --invoke-->  Tauri commands (lib.rs)  -->  recorder / finalize / transcribe
                 <--events--  emitted by background tasks
```

- The frontend never accesses the disk directly: everything goes through the commands in `lib.rs`,
  exposed on the TS side in `app/src/api.ts` (one call = one command).
- MP3 audio is played by the webview via `convertFileSrc` (`asset` protocol, scope `**`).

## Global state (`AppState`, `lib.rs`)

| Field | Role |
|---|---|
| `icons` | `app_icon(exe)`: application icon (Windows: `SHDefExtractIconW`, macOS: `NSWorkspace iconForFile:`, 64 px) as a PNG data URL. Disk cache `icons/<exe>.png`, re-extracted after 7 days, to show the icon of a closed app. `TrackMeta.exe` links a track to its app |
| `settings` | Settings in memory, saved in `%APPDATA%\com.vocailo.app\settings.json`. API keys and server token encrypted with DPAPI (`dpapi:<hex>`, readable only by the same Windows account); an old plaintext value is read, then encrypted on the next save |
| `recording` | Active recording (`ActiveRecording`), only one at a time |
| `busy` | Sessions being finalized or transcribed (avoids duplicates) |
| `downloading` | Whisper model being downloaded |
| `Dictation` (separate state, `dictation/mod.rs`) | Dictation: shortcut command queue, listening dictation, dictations being transcribed |

## Backend language (`l10n.rs`)

- `Lang` (fr, en, es, de) read from `Settings.language`. Empty or unknown: English.
- Global current language (`AtomicU8`), updated at startup and by `save_settings`.
- `tr!("fr", "en", "es", "de")` translates a message (`{x}` captures allowed). `lang().pick([..])`
  picks a value.
- Translated: displayed errors, recording warnings, track names, `transcribe-progress`
  stages, local model labels, `reason`, Markdown. The original technical text
  (`e.to_string()`) stays as is.
- `user_name` empty by default: `l10n::user_name()` replaces it with Moi, Me, Yo or Ich.
- Cancelling a model download: error with the stable code `cancelled`, translated by the interface.

## Launch at startup (`autostart.rs`)

- `autostart` setting, on by default (also for existing settings: missing field = true).
  Switch at the top of the General panel in Settings.
- Windows: `Vocailo` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
  (`"<exe>" --autostart`), removed on uninstall (`src-tauri/installer.nsh`).
- macOS: LaunchAgent `~/Library/LaunchAgents/com.vocailo.app.plist` (`RunAtLoad = true`).
- Written or removed at launch and on each `save_settings`: follows the exe if it moves,
  and restores itself after an update. Never in a development build (`debug_assertions`).
- Minimized main window (Windows): its webview is hidden, so rendering stops until restore.
- Launched with `--autostart`, the window starts minimized: no notification area, closing it
  quits the app and stops dictation.

## Usage statistics (`telemetry.rs`)

- On by default, can be turned off (`telemetry` setting). Switch in Settings, with an ⓘ that says what is sent.
- Body sent: `{"app": "vocailo", "id", "version", "lang"}`. `id` = `install_id`, a random UUID v4
  created the first time settings are loaded. `save_settings` always keeps the backend
  value: the interface cannot change it.
- A background task sends a `POST /ping` 20 s after launch, then every 12 h, if the
  setting is on. 10 s timeout, errors ignored: must never get in the app's way.
- The server (Cloudflare Worker + D1) and the dashboard are private, outside this repo. One row
  per app, install and day, no IP stored.

## Commands

All synchronous commands are declared `#[tauri::command(async)]`: without this, they
run on the window thread and freeze it. Long jobs go to a thread
or a tokio task and reply with events.

Adding a command: the function in `lib.rs`, its name in `generate_handler!`, its typed call
in `api.ts`, and the matching line below if it emits events.

## Events (Rust to React)

| Event | Payload | Emitted by |
|---|---|---|
| `sessions-changed` | none | end of finalization, recovery, deletion |
| `finalize-progress` | `{ id, progress }` | MP3 encoding after stop |
| `transcribe-progress` | `{ id, progress, stage }` | transcription |
| `transcribe-done` / `transcribe-error` | `{ id }` / `{ id, error }` | transcription |
| `model-download` | `{ id, received, total }` then `{ done }` or `{ error }` | model download |
| `app-error` | `{ id, error }` | background task errors |
| `summary-start` / `summary-done` / `summary-error` | `{ id }` / `{ id }` / `{ id, error }` | Claude summary (`docs/transcription.md`, Claude section) |
| `dictation` | `{ phase, mode, elapsed, level, text, error }` | dictation: overlay state (`docs/dictation.md`) |
| `dictation-history` | none | dictation history changed |
| `dictation-shortcuts` | `["hold" \| "toggle"]` | shortcuts refused by the system after re-registration |

Listening on the React side: `App.tsx` (sessions, jobs, toasts), `localEngine.ts` (downloads).

## Data on disk

| Location | Content |
|---|---|
| `Documents\Vocailo\<date>\` (configurable) | One session, see below |
| `%APPDATA%\com.vocailo.app\` | `settings.json`, `models\` (downloaded Whisper models and `diarize\` diarization), `stats.json` (local engine performance), `icons\` (cached app icons), `dictation\` (dictation history) |
| App resources | Silero VAD (`silero_vad.onnx`, 630 KB); Whisper + diarization models added only in the offline installer |

With Claude installed, the recordings folder also holds `CLAUDE.md` and `meetings.md`
(`docs/transcription.md`, Claude section).

Structure of a session (`session.rs`):

```text
<date>/
  transcript.md          final transcript
  summary.md             summary by Claude (optional)
  notes/                 written by Claude in a discussion (optional)
  mix.mp3                mix of all tracks
  <source>/<source>.mp3  one folder per source (WAV while recording)
  .vocailo/              internal: session.json, transcript.json, cache *.peaks<N>.json
```

- Source folder name: `session::slug(label)`. Lowercase, accents removed, everything else turned into
  `-`, 24 characters max. Empty or reserved on Windows (`con`, `nul`, `com1`...): `source<N>`.
  Duplicate: suffix `-2`, `-3`.
- `TrackMeta.wav` and `.mp3` are relative to the session folder, separator `/`.
- Old sessions (everything at the root): `session.json` and `transcript.json` are read from the root
  as a fallback (`find_sys_file`), then moved into `.vocailo/` on the next write
  (`write_sys_file`). Their MP3s stay at the root.

`session.json` is rewritten on each state change (`recording`, `finalizing`, `ready`, `failed`).
A session left in `recording` with no active capture at startup is marked `interrupted` and
can be recovered.
