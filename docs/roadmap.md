# Plan: call recorder + transcription

## Decisions
- **Target**: Windows first (Windows 10 2004+ / 11); architecture ready for macOS (ScreenCaptureKit / Core Audio Taps) and Linux (PipeWire).
- **Manual recording only**, visible indicator while recording.
- **Sources**: mic + list of apps playing sound (multiple selection, saved favorites) + "all system sound" option as a fallback.
- **Capture**: WASAPI Process Loopback (per process and its children) + WASAPI mic. One track per source.
- **Crash safety**: continuous writing to disk (16-bit mono WAV whose header is updated every second + session.json), recovery offered on restart. The final MP3 is encoded on stop.
- **Outputs**: mixed MP3 + separate tracks kept for transcription.
- **Transcription**: after recording. Language detected automatically, language switches and Franglais handled.
  - The mic is diarized too (in-person meeting): a single voice is "Me", several voices are all speakers. The forced speaker count is a total for the session.
  - Engines (common interface):
    1. **Local NVIDIA**: Python sidecar (Whisper large-v3 via transformers + pyannote 3.1 + Silero VAD).
    2. **Personal server**: FastAPI backend in Docker on Linux, ROCm (RX 6900 XT), same chain.
    3. **Cloud API**: Deepgram Nova-3 `multi` / ElevenLabs Scribe / OpenAI (user's API key).
- **Format**: **Markdown** transcript (renamable speakers, timestamps).

## Stack
- **App**: Tauri 2, Rust core (capture `windows` crate, mixing, MP3 encoding via LAME/`mp3lame-encoder`), UI React 19 + TypeScript + Tailwind 4.
- **Transcription**: Python (FastAPI), the same code serves as local sidecar and remote server.

## Status (27/11/2026)
- [x] WASAPI capture (mic, system, per app): tested on the dev machine (Discord, PowerShell).
- [x] Crash-safe WAV writing + recovery, MP3 encoding (tracks + mix): tested.
- [x] Tauri app: sources, favorites, VU meters, sessions, player, transcription, speaker renaming, settings.
- [x] Engines: in-house service (local/remote), Deepgram, ElevenLabs, OpenAI: **not tested for real** (no GPU/key here).
- [x] Docker ROCm for the AMD server: **not tested** (to validate on the server).

## Initial steps
1. Capture prototype: list audio processes, capture Discord + mic → WAV. *(technical point to validate first)*
2. Tauri app: source selection UI, record/stop, timer, VU meters, crash recovery, MP3 export.
3. Transcription service (FastAPI) + ROCm Dockerfile + local CUDA mode.
4. Adapters for cloud APIs.
5. Track merge → Markdown, speaker renaming, session history.

See `ideas.md` for future leads (Discord bot).

## Status (28/11/2026): embedded local engine
- [x] Local transcription built into the binary (whisper.cpp + ONNX Runtime), no more Python on the user side.
      Tested on CPU on a real recording (mic + Discord, diarization): clean text, correct speakers.
- [x] Hardware detection (DXGI, cores, RAM) → recommended model; download on first use with progress/cancel.
- [x] UI: "On this PC" by default, "Download the model and transcribe" button, Settings card (models, GPU), other engines collapsed.
- [x] NSIS installer ~36 MB, no DLL outside Windows (static CRT).
- [ ] GPU build (`--features gpu`): needs the Vulkan SDK on the build machine, to validate on RTX 3080.
- [x] Ship the Vulkan loader with the exe (machines without a GPU driver).
- [x] Reconnect when the captured app is restarted, encrypted API keys (DPAPI), offline installer.
- [x] Linux capture backend (`pactl`/`parec`): compiled, not tested.
- [x] macOS backend (Core Audio + Process Taps 14.2+, Metal, dictation, DMG CI): written, to validate on a Mac.
