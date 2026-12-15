# Capture and recording

## Capture (`src-tauri/src/audio/`)

`audio/mod.rs` defines the common interface. `windows.rs` (WASAPI), `macos.rs` (Core Audio + Process
Taps) and `linux.rs` (PulseAudio / PipeWire) implement it; `unsupported.rs` is the fallback elsewhere.

| Source | WASAPI technique |
|---|---|
| Mic | Shared capture client |
| Whole system | Loopback of every active output, mixed (re-listed every 2 s: a headset plugged in mid-call is picked up) |
| One application | Process loopback (Windows 10 2004+): the process and its children, so Discord and its subprocesses |

- Output of `capture_loop()`: timestamped mono f32 blocks at 48 kHz.
- `list_apps()` only lists processes that have an audio session. A silent application may
  therefore not appear: the interface shows missing favorites grayed out.
- Application restart: process loopback is tied to a pid. `capture_loop()` checks every
  2 s (`WATCH_EVERY`) that the pid still exists, otherwise it reopens the stream on the new instance.
  The track contains silence during the absence. An application stream error also triggers
  a reconnection instead of stopping the track. A lost output is dropped and reopened the same way.
- Audio routers (Sonar, Voicemeeter, VB-Audio, AudioRelay: `ROUTERS`) forward their sound to a real
  output: their virtual cards are left out of the system capture so the sound is not doubled, unless
  they are the only outputs or the health check below adds them.

### Health check (Windows)

Loopback can deliver silence while the source plays (process loopback of Discord silent for no
reason, sound routed to a virtual card). Every 250 ms `capture_loop()` reads the Windows peak meters
(`IAudioMeterInformation`): each output, and each session of the app's processes. Every 2 s it
compares them with the captured peak. Playing (`PLAYING`, 0.01) but silent track (`HEARD`, 0.0005):
- after 2 windows the stream is restarted (system: with routers; app: on the process that actually
  plays, alternately its root with its tree and the process alone), then again every 5 windows;
- after 3 windows the track is flagged `silent` (`TrackHealth`): `TrackStatus.silent`, a
  "No sound captured" badge on the recording screen and an amber icon in PIP;
- sound back: the flag is cleared.

Every event (outputs captured, restarts, lost outputs, app closed) is noted with its time in
`TrackHealth.issues`, saved as `TrackMeta.issues` in `session.json`, and shown as a warning icon on the
track chip of the session (tooltip). Mic tracks are not checked (silence is normal there).

### macOS (`macos.rs` + `src/macos/bridge.m`)

Uses Core Audio and Core Audio Process Taps (macOS 14.2+), through an Objective-C bridge (`bridge.m`,
compiled by `build.rs` with `cc`). No virtual driver needed.

| Source | Core Audio technique |
|---|---|
| Mic | Core Audio input device (`AudioDeviceCreateIOProcID`), resampled to mono f32 48 kHz if needed |
| Whole system | Global `CATapDescription` excluding Vocailo's processes, wrapped in a private aggregate device |
| One application | `CATapDescription` mixing all the app's Core Audio processes (including its Electron / browser helpers) |

- Application key: lowercase bundle ID (`com.hnc.discord`, etc.), resolved by walking up the
  process hierarchy to the owning `.app` application.
- Monitoring every 2 s (`WATCH_EVERY`): a fingerprint of the Core Audio process objects is used
  to reopen the tap if the application restarts or launches a new audio helper.
- Permissions: `NSMicrophoneUsageDescription` and `NSAudioCaptureUsageDescription` in
  `src-tauri/Info.plist`.

### Linux (`linux.rs`)

Uses `pactl` and `parec` (`pulseaudio-utils` package, also works with `pipewire-pulse`):
no build dependency. `parec` outputs mono 48 kHz float directly.

| Source | Command |
|---|---|
| Mic | `parec -d <source>` (`@DEFAULT_SOURCE@` by default) |
| Whole system | `parec -d @DEFAULT_MONITOR@` |
| One application | `parec --monitor-stream=<sink-input index>` |

- Application key: `application.process.binary` (without `.exe`), read from `pactl -f json list sink-inputs`.
- An application with several streams (browser): only the first active stream is captured.
- Same monitoring every 2 s: if the stream disappears, we follow the new one.
- Not tested on a real Linux machine (only compiled). The whole app has no Linux build yet.

## Recording (`recorder.rs`)

Two threads per track:
1. **Capture**: sends the timestamped blocks.
2. **Writing**: mono 16-bit 48 kHz WAV, header updated every second. A crash loses
   at most one second.

Synchronization: loopback delivers nothing when the application is silent. The writer compares the arrival
time of each block with the number of samples written and fills gaps longer than 100 ms with
silence. All tracks stay aligned on the recording clock.

The level (VU meter) of each track is exposed via `record_status`, polled every 120 ms by
the interface.

## Finalization (`finalize.rs`)

On stop, or during a recovery after a crash, streamed so hours of audio are not loaded
into memory:
1. WAV headers are repaired;
2. one MP3 per track, next to its WAV in the source folder (used by transcription);
3. `mix.mp3` at the session root, the mix of all tracks, at the configured bitrate (`mix_bitrate`);
4. WAVs are deleted, unless `keep_wav`.

## Import (`import.rs`)

The Import button of the Sessions list (or a file dropped on the window while that view is open) turns
an existing file into a session, through the `import_audio` command:
1. `import::create`: session folder (id = date, suffix `-2` on collision), title = file name,
   one track of kind `file` (diarized like an application track), status `finalizing`;
2. background thread: `chunks::decode_mono` streams the file through Symphonia, downmixes to mono,
   a streaming linear resampler converts to 48 kHz, written as the track WAV;
3. then the normal finalization. `finalize-progress`: 0 to 0.5 decoding, 0.5 to 1 MP3.

Formats (Symphonia features in `Cargo.toml`): MP3, WAV, AIFF, CAF, FLAC, Ogg Vorbis, AAC and ALAC in
MP4/M4A/MOV, Matroska/MKA. The first decodable audio track of a video is used. Opus is not
supported by Symphonia. A failure marks the session `failed` with the error.

## Testing without the interface

`cargo run --example probe -- <folder> [seconds]` (in `src-tauri`) lists the sources, records and finalizes: useful to
validate capture after a change to `audio/` or `recorder.rs`.
