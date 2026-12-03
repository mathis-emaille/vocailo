<p align="center">
  <img src="docs/assets/header.svg" alt="Vocailo: free offline voice dictation and call transcription for Windows, powered by Whisper" width="100%">
</p>

<h1 align="center">Vocailo</h1>

<p align="center">
  <b>English</b> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b>Free, offline voice dictation for Windows.</b><br>
  Press a shortcut, speak, and your words appear where your cursor is, in any app. Speech
  recognition runs on your PC with Whisper: your voice never leaves your computer.<br>
  Also records your calls (Discord, Teams, Zoom, Google Meet) and transcribes them by speaker.
  No subscription, no account.
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest">Download</a> ·
  <a href="#voice-dictation">Dictation</a> ·
  <a href="#call-recording">Call recording</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="docs/">Documentation</a> ·
  <a href="#support">Support</a>
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest"><img src="https://img.shields.io/github/v/release/mathis-emaille/vocailo?label=release" alt="Latest release"></a>
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License AGPL-3.0"></a>
  <a href="https://paypal.me/MathisEma"><img src="https://img.shields.io/badge/PayPal-Support%20the%20project-00457C?logo=paypal&logoColor=white" alt="Support on PayPal"></a>
</p>

---

## Voice dictation

Write emails, messages, documents or prompts with your voice, in any Windows application.

- **Works everywhere**: press the shortcut, speak, and the text is pasted at your cursor: browser,
  Slack, Word, VS Code, ChatGPT...
- **Two shortcuts**: hold `Ctrl+Shift+Space` while you speak, or press `Ctrl+Alt+Space` once to
  start and once to stop. `Esc` cancels. Both can be changed.
- **Instant text**: Vocailo transcribes while you speak, so the text appears as soon as you stop,
  even after several minutes of dictation.
- **Private**: speech recognition runs on your PC. Your voice is never sent online, and there is
  nothing to pay per minute.
- **Accurate**: Whisper keeps up with fast speech, adds punctuation and understands about 100
  languages, detected automatically, even mixed in one sentence.
- **Always ready**: Vocailo starts with Windows, minimized. This can be turned off.
- **Local history**: your recent dictations stay on your PC, ready to copy again, and are deleted
  automatically (after 3 days by default).

## Call recording

Record a call and get a transcript that shows who said what.

- **One track per source**: your microphone and the audio of specific applications (Discord, Teams,
  Zoom, browser...) are recorded separately, with no virtual audio cable.
- **Per-speaker transcription**: your track is attributed to "Me", other voices are separated
  automatically (diarization). Language is detected, mixed-language speech is handled.
- **100% local by default**: whisper.cpp and sherpa-onnx are built into the app. The GPU is used
  when available (Vulkan: NVIDIA, AMD, Intel), otherwise the CPU.
- **Crash resistant**: audio is written to disk continuously. After a crash, the recording is offered
  for recovery.
- **Follows your apps**: if the recorded application is closed and reopened, capture resumes.
- **Simple outputs**: a `mix.mp3`, one MP3 per track and a `transcript.md` with timestamps and
  renamable speakers.
- **Engine of your choice**: local, your own GPU server, or a cloud API (Deepgram, ElevenLabs,
  OpenAI) with your own key, stored encrypted.

## Installation

Download the installer from the [latest release](https://github.com/mathis-emaille/vocailo/releases/latest).

| File | Size | For whom |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 MB | The transcription model is downloaded on first use, chosen for your hardware |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 MB | Offline machines: Whisper Turbo model included |

Requirements: Windows 10 (version 2004) or Windows 11. The app updates itself.

> [!IMPORTANT]
> Tell participants before recording: the law requires it in many countries.
> Use a headset, otherwise your microphone also picks up the other speakers.

## How call recording works

```mermaid
flowchart LR
  A[Microphone] --> R[Recorder<br>continuous WAV]
  B[Application] --> R
  R --> M[MP3 per track + mix.mp3]
  M --> T{Engine}
  T --> L[Local<br>whisper.cpp + diarization]
  T --> S[Own server]
  T --> C[Cloud API]
  L & S & C --> MD[transcript.md]
```

1. **Capture**: on Windows, WASAPI *process loopback* captures only the audio of one process and its
   children. Fallback option: all system audio.
2. **Writing**: 48 kHz mono WAV whose header is updated every second. Tracks stay aligned, silences
   are filled.
3. **Finalization**: on stop, each track and a mix are encoded to MP3.
4. **Transcription**: voice activity detection, speaker separation, Whisper, then chronological merge
   of all tracks into `transcript.md`.

Sessions are stored in `Documents\Vocailo\<date>\` (folder can be changed).

## Transcription engines

| Engine | Where it runs | Diarization | Cost |
|---|---|---|---|
| **On this PC** (default) | Your machine | pyannote 3.0 + WeSpeaker | Free |
| Remote server | Your GPU server (NVIDIA or AMD) | pyannote 3.1 | Free |
| Deepgram | Cloud | Native | Your API key |
| ElevenLabs | Cloud | Native | Your API key |
| OpenAI | Cloud | Native | Your API key (25 MB max per track) |

### On this PC

The model is chosen based on your hardware, and can be changed in Settings.

| Hardware | Model | Download |
|---|---|---|
| Dedicated GPU with 6 GB or more | Large v3 | 2.9 GB |
| Dedicated GPU with 3 to 6 GB | Large v3 (quantized) | 1 GB |
| Integrated GPU, small GPU, or CPU with 8+ threads | Large v3 Turbo | 547 MB |
| Small CPU | Small | 181 MB |

### Remote server (optional)

To offload transcription to a machine with a GPU, the [`transcriber/`](transcriber/) folder provides
a token-protected Python service (FastAPI, Whisper large-v3, pyannote 3.1).

1. Create a read token on [Hugging Face](https://huggingface.co/settings/tokens) and accept the terms
   of [speaker-diarization-3.1](https://huggingface.co/pyannote/speaker-diarization-3.1) and
   [segmentation-3.0](https://huggingface.co/pyannote/segmentation-3.0). Without this token,
   transcription works without speaker separation.
2. Configure the service:

   ```bash
   cd transcriber
   cp .env.example .env   # TRANSCRIBER_TOKEN=$(openssl rand -hex 32), HF_TOKEN=...
   ```

3. Start it for your GPU:

   | GPU | Command |
   |---|---|
   | AMD (ROCm, Linux) | `docker compose up -d --build` |
   | NVIDIA (Linux) | `docker build -f Dockerfile.cuda -t vocailo-transcriber . && docker run -d --gpus all --env-file .env -p 8765:8765 vocailo-transcriber` |
   | NVIDIA (Windows, no Docker) | `./setup-windows.ps1` then `./run-local.ps1` |

4. In Vocailo: *Settings > Other engines > Remote server*, enter `http://<server>:8765` and the
   token, then "Test connection".

> [!WARNING]
> Outside your local network, put the service behind an HTTPS reverse proxy or a VPN: otherwise the
> token travels in clear text.

<details>
<summary>Service API</summary>

```
GET  /v1/health              -> { ok, device, model, loaded, diarization }
POST /v1/jobs  (multipart)   file, diarize, min_speakers?, max_speakers?  -> { id }
GET  /v1/jobs/{id}           -> { status: queued|running|done|error, progress, stage, result?, error? }
     result = { duration, language, segments: [{ start, end, speaker, text, lang }] }
```

</details>

## Build from source

```
app/          Desktop app (Tauri 2: Rust + React, TypeScript, Tailwind)
transcriber/  Optional transcription service (Python, FastAPI)
docs/         Technical documentation (French)
```

Requirements (Windows): Rust (MSVC toolchain), Node 20+, Visual Studio with C++ tools, and libclang
for bindgen. For the GPU build: the [Vulkan SDK](https://vulkan.lunarg.com/sdk/home).
Machine-specific paths are set in `app/src-tauri/.cargo/config.toml`.

```powershell
cd app
npm install
npm run tauri dev     # development, CPU
npm run dev:gpu       # development, GPU (Vulkan)
npm run tauri build   # NSIS installer
```

Details, headless tests and known pitfalls: [`docs/build-and-release.md`](docs/build-and-release.md)
and [`docs/gotchas.md`](docs/gotchas.md).

## Platforms

| System | Status |
|---|---|
| Windows 10 2004+ / 11 | Supported |
| Linux (PulseAudio, PipeWire) | Capture written, not yet built or tested |
| macOS | Not supported yet |

## FAQ

### Is it a free alternative to Wispr Flow or Windows voice typing?

Yes. Like Wispr Flow, Vocailo lets you dictate in any application, but speech recognition runs on
your PC: free, offline, and your voice is never sent to a server. Unlike Windows voice typing
(Win+H), it works fully offline with Whisper and understands about 100 languages.

### Is Vocailo free?

Yes. Vocailo is free and open source (AGPL-3.0), with no account, no subscription and no usage limit.

### Does it work offline?

Yes. Dictation, transcription and speaker diarization run on your PC with whisper.cpp and sherpa-onnx. An
offline installer includes the model, so nothing is downloaded after installation.

### Can it record Discord, Teams, Zoom or Google Meet calls?

Yes. Vocailo captures the audio of any Windows application, without a virtual audio cable or a bot
in the call. Your microphone and each application go on separate tracks.

### Which languages are supported?

Every language supported by Whisper (around 100), detected automatically, including calls that mix
several languages.

### Is it an alternative to Otter, Fireflies or Krisp?

For recording and transcribing calls, yes, with one difference: everything stays on your machine.

### Is my data collected?

Only a small usage ping, which you can turn off. It only helps me know whether the app is actually
used. Twice a day, Vocailo sends the app version, the interface language and a random id
generated at installation. Nothing about your recordings, transcripts or account, and no IP address is stored. To
turn it off: Settings > Usage statistics.

## Contributing

Issues and pull requests are welcome. Start with [`docs/architecture.md`](docs/architecture.md) for a
map of the code, and [`docs/ideas.md`](docs/ideas.md) for ongoing ideas (multitrack Discord bot,
summaries, microphone echo removal).

## Support

Vocailo is free and open source. If it saves you time, you can support its development on
[PayPal](https://paypal.me/MathisEma). Thank you!

## Acknowledgements

[whisper.cpp](https://github.com/ggerganov/whisper.cpp) ·
[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## License

Vocailo is licensed under the [GNU AGPL-3.0](LICENSE). You can use, modify and share it. Any
modified version you distribute, or run as a network service, must be published under the same
license with its source code.

The Vocailo name and logo are not covered by this license.
