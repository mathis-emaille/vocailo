# Dictation

Speak, then the text is pasted where the focus is (any application).
Code: `app/src-tauri/src/dictation/` (backend), `app/src/views/DictationView.tsx` (settings and
history), `app/src/views/DictationOverlay.tsx` (floating pill).

## Shortcuts

Global shortcuts (`tauri-plugin-global-shortcut`), re-registered on each `save_settings`, under a lock (two saves close together run in parallel). A shortcut refused by Windows (taken by another app, or identical to the other one) does not make `save_settings` fail: it is recorded in `Dictation::conflicts`, emitted by `dictation-shortcuts` and readable through `dictation_shortcut_conflicts`. The interface shows it in red on the field.

| Setting | Default | Behavior |
|---|---|---|
| `dictation_hold` | `Ctrl+Shift+Space` | Listens while the key is held down, transcribes and pastes on release. Short press (< 350 ms): listening stays locked, a new press ends it |
| `dictation_toggle` | `Ctrl+Alt+Space` | One press starts, the next one transcribes and pastes |
| Esc | | Only while listening: cancels (registered then removed for each dictation) |

Dictation settings: two panels under the view's hero (Shortcuts, and Transcription:
engine, model, clipboard, deletion). `dictation_enabled` turns off all shortcuts. `dictation_hold_on` and
`dictation_toggle_on` each turn off their own without losing the combination. The view's "Dictate" button acts like the toggle
shortcut (`dictation_toggle`). Shortcut format: the one from `global-hotkey` (`Ctrl+Alt+Space`,
`Super+F9`). Without a modifier, the interface only accepts F keys.

All shortcut events go through a single thread (`worker`): the press / release order
stays correct even if opening the mic takes 100 to 300 ms.

## Flow

1. Press: active window saved, overlay shown, mic opened (`audio::capture_loop`, mic
   from `dictation_mic`, see below).
2. Writing: 48 kHz brought down to 16 kHz (average of 3 samples), `part-NNN.wav` chunks of 5 s
   (`PART_SECONDS`), header updated every second. A crash loses at most 1 s.
   Local engine: the same audio (read back as 16-bit, as on disk) also goes to `live_thread`,
   which transcribes during listening with `native::Live` (see `docs/transcription.md`). Each block of
   28 s of speech is transcribed as soon as it is complete.
3. End: under 0.4 s = ignored. Otherwise transcription by the `dictation_engine` engine:
   - `local`: `live_thread` transcribes the last block and returns the text. So only one block
     is left to wait for. On error, fallback to `native::transcribe_pcm` on the audio read back from disk. Model:
     `dictation_local_model` if set, otherwise the calls model (`local_model`). Cancellation:
     `live_cancel`, the thread stops without transcribing the end;
   - external engine (server, Deepgram, ElevenLabs, OpenAI): the audio is encoded as
     `audio.mp3` 64 kbps in the entry folder (`finalize::write_mp3`), then sent by
     `transcribe::transcribe_dictation`. Model: the one set for this engine. Disconnected engine:
     the interface falls back to `local`.
4. Paste: waits for modifiers to be released (otherwise Ctrl+V / Cmd+V becomes Ctrl+Alt+V),
   focus given back to the original window, text put in the clipboard, Ctrl+V (Windows,
   `SendInput`) or Cmd+V (macOS, `CGEventPost`, Accessibility permission required) simulated. If
   `dictation_restore_clipboard`, the previous clipboard content (all its formats: text, image,
   files...) is copied before and put back 700 ms after (Windows: GDI handles ignored, recreated from
   `CF_DIB`; macOS: `NSPasteboardItem`).
   Paste refused: the text stays copied and the overlay says so.

Mic: `dictation_mic` (Dictation > Transcription). Empty: the recording mic (`mic_device_id`),
`default`: the system default, otherwise a device id.

Volume: if `dictation_duck` (on by default), application audio drops to `dictation_duck_level` % (20 by default, slider in the Dictation view) during
listening and comes back at the end (`os::Duck`). On Windows: per-session volume (`ISimpleAudioVolume`)
on all active outputs (SteelSeries Sonar, Voicemeeter, AudioRelay mixers, system sounds
and Vocailo are excluded). On macOS: main volume of the default output
(`kAudioHardwareServiceDeviceProperty_VirtualMainVolume`). A volume changed by the user during
listening is not restored.

Mute a voice app: `dictation_mute_keys` (empty by default, shortcut field in the Dictation view)
is pressed system-wide when listening starts and again when it ends (`os::send_shortcut`,
`SendInput` with scan codes), meant for a mute toggle such as Discord's "Toggle Mute" keybind.
Modifiers still held from the dictation shortcut are released first so the app sees the exact
combo. The end press only happens if the start press was sent. It is a toggle: if the app was
already muted, dictation unmutes it until the end. Windows only.

Target app: `dictation_mute_app` (an exe, empty = "Always", the generic shortcut). When set, the
shortcut is only pressed if a process with that exe name holds an active capture session on any
input device (`audio::capturing`): voice apps open the mic only during a call. Picking an app in
the selector calls `detect_mute_keys(exe)` (`dictation::mute`), which fills the shortcut when it
can be read; the user can still change it:
- Discord (stable, PTB, Canary): the enabled `TOGGLE_MUTE` keybind from
  `%APPDATA%\<discord>\Local Storage\leveldb`. The newest `.log` or `.ldb` holding a `keybinds`
  entry wins; `.ldb` tables are read with a minimal LevelDB table reader and Snappy decoder (no
  extra crate). Mouse buttons are not sendable, so they give no result.
- Teams (`ms-teams.exe`, `teams.exe`): `Alt+Super+K`, the Windows call mute.

Only one dictation at a time: a shortcut during a transcription starts nothing.

## Overlay

`dictation` window created at startup, hidden: transparent, borderless, always on
top, `focusable(false)`, click-through (`set_ignore_cursor_events`). It loads
`index.html#dictation`; `main.tsx` mounts only `DictationOverlay` there. Dedicated capability:
`capabilities/dictation.json` (events only).

Position: under the text cursor (`GetGUIThreadInfo` on Windows, `AXUIElement` on macOS if
Accessibility is allowed), otherwise centered at the bottom of the active window (Chrome, Electron and most
modern apps do not expose their cursor). Bounded to the screen's work area.
After `show()`, focus is given back to the target window just in case.

`dictation` event: `phase` among `starting`, `listening`, `transcribing`, `done`, `empty`,
`cancelled`, `error`, `hidden`. While listening, one update every 40 ms with `level` and
`elapsed` and an empty `mode` (keep the previous mode). `hidden` starts the exit animation, the window
is hidden 260 ms later. Sounds (`sfx`) are played by the overlay and follow the `sounds` setting.

## History

`%APPDATA%\com.vocailo.app\dictation\<date-time-ms>\`: `entry.json` (text, duration, status) and the
audio chunks (plus `audio.mp3` if an external engine was used). Statuses: `recording`, `transcribing`, `done`, `failed`. A `recording` or
`transcribing` entry that is not in progress is marked `interrupted`: "Transcribe" resumes it from
the audio (`dictation_retry`, without pasting). Reading the chunks tolerates a non-finalized WAV header.

Automatic deletion: `dictation_retention_min` (default 3 days, 0 = never), at startup, every
10 minutes and on each settings save.

Commands: `dictation_list`, `dictation_delete`, `dictation_clear`, `dictation_retry`,
`dictation_toggle`, `dictation_cancel`, `dictation_shortcut_conflicts`, `detect_mute_keys`, `copy_text`. `dictation-history` event on each change.

## Limits

- Windows and macOS for pasting and cursor position (Accessibility required on macOS). Elsewhere, the text is copied.
- Pasting into an app run as administrator is impossible from a non-elevated Vocailo (UIPI).
- A shortcut already taken by another app fails to register: error shown in a toast.
