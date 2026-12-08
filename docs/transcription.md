# Transcription

## Principle (`transcribe/mod.rs`)

Each track is transcribed separately, with diarization, then everything is merged in chronological order:
- **mic track**: a single voice (or no diarization): it is the user (`user_name`,
  otherwise "Me" translated). Several voices (`voices`, in-person meeting): nothing tells which one
  is the user, all become speakers, to be renamed. A user voice
  split in two by mistake is fixed by forcing the total count;
- **app or system tracks**: "Speaker 1", "Speaker 2"... Numbering
  continues from one track to the next.

Speaker count: detected automatically by default. The user can force the **total number
of people in the session**, including themselves, across all tracks, when starting a transcription
(`SpeakerStepper` next to the button, `speakers` of `transcribe_session`, 1 to 99). It applies to this
transcription only. It is not a global setting: the right number changes from one meeting to the next.

| Engine | Effect of `speakers` (total) |
|---|---|
| Local | split between tracks (`diarize::split_total`), then exact number of groups forced in the AHC dendrogram of each track. Without a value: threshold 0.70 and small groups reattached. |
| Remote server | one track: `min_speakers` = `max_speakers`. Several: `max_speakers` = total minus (tracks - 1) (`Count::per_track`) |
| ElevenLabs | `num_speakers` (a maximum for ElevenLabs), same bound per track |
| Deepgram, OpenAI | ignored (field hidden) |

Splitting the total (local engine): a voice stays on its track, each track keeps its own
clustering (mic and app go through different audio chains, comparing them would merge
by chain). We start from the number detected per track. Too many voices: we merge the closest pair,
across all tracks (distance of the next merge in the dendrogram). Not enough: we split the
most heterogeneous group (distance of the last merge). A track with speech keeps at least
one voice. Test: `total_is_split_between_tracks`.

Result: `.vocailo/transcript.json` (segments, renamable speakers) and `transcript.md` at the session root (`markdown.rs`).

## Engines

| Engine | File | Note |
|---|---|---|
| `local` (default) | `native/` | Embedded in the exe, offline, nothing to install |
| `remote` | `server.rs` | Client of the Python service `transcriber/` (GPU server) |
| `deepgram`, `elevenlabs`, `openai` | `cloud.rs` | User's API key, cost estimated by `pricing.rs` |

External engines are optional. An engine is "connected" when its credentials are saved
(`isConnected()` in `api.ts`). Only the local engine and connected engines appear in the
transcription list, and the local engine stays selected by default.

`check_engine` makes a real call to the service: `/v1/health` (server), model list (Deepgram,
OpenAI), `/v1/user` (ElevenLabs). `check_engine` and `list_models` accept a `draft` (unsaved
settings): the UI checks the credentials before saving them.

`chunks.rs` splits a track into speech turns for cloud models without timestamps, and provides
`decode_mono_16k()` (MP3 to 16 kHz PCM decoding), reused by the local engine and the waveform.

## Local engine (`native/`)

Pipeline of `native::transcribe()` (file) and `native::transcribe_pcm()` (16 kHz audio in memory, used by dictation):
1. decoding to mono 16 kHz;
2. speech regions: Silero VAD v4 (`native/vad.rs`, ONNX Runtime), then merging of close regions (`PAD` 0.2 s, max gap 1 s,
   max region 30 s);
3. **packing into blocks**: regions are joined into blocks of at most 28 s, separated by 1 s of
   silence. Whisper always encodes a 30 s window: one pass per block instead of one per turn,
   about 4 times faster;
4. Whisper places each word (token) at its time in the track using DTW timestamps (`t_dtw`);
5. session tracks (mic included): **diarization in parallel with Whisper** (`native/diarize.rs`, Rust pipeline
   on ONNX Runtime: pyannote 3.0 segmentation + 3D-Speaker CAM++ embeddings + AHC clustering by
   centroids, pyannote 3.1 style). Each word gets the voice speaking at its time (`speaker_at`:
   the shortest turn containing it, otherwise the closest). Diarization failed: transcription
   without speakers;
6. grouping (`group`): text is only split if the block or the voice changes, or after a
   pause of more than 1.5 s (`MERGE_PAUSE`).

Diarization (`native/diarize.rs`, ONNX Runtime CPU):
- **On-demand models** (`native/models.rs`, `DIAR_ASSETS`): `segmentation-community-1.onnx` (5.9 MB) and
  `campplus-voxceleb.onnx` (29.6 MB) are downloaded automatically into `<models_dir>/diarize/` on
  the first local session transcription (existing progress bar). Only `silero_vad.onnx`
  (630 KB) stays embedded in the installer so dictation works offline right away.
- **Batched segmentation**: 10 s windows shifted by 2 s, passed in batches of 16 to pyannote 3.0
  (powerset decoding from 7 classes to 3 local speakers).
- **CAM++ embeddings and active CMN**: Kaldi filter bank (80 mel bands) extracted only on
  clean speech frames (a single active speaker), then mean subtraction (CMN) on these
  active frames only. Avoids the drift caused by exact digital silences (`0.0`) of VoIP apps
  (Discord, Teams) which otherwise split a single voice into several speakers.
- **AHC clustering, pyannote 3.1 style**: centroid linkage (`kodama::Method::Centroid`) on
  L2-normalized embeddings (threshold 0.70, minimum group size 12 lowered to 10% on short
  tracks), small groups reattached to the closest centroid, then constrained assignment
  without duplicates per window and exclusive reconstruction by overlap with temporal smoothing.
- **Dendrogram computed once per track** (`Dendro`, kept in `Analysis`): automatic
  detection, splitting of a total and final clustering share it.
- **Too-short voices** (automatic detection only): a voice with less than 4 s of speech in
  total (`MIN_VOICE_S`) is not a person. We cluster with that many fewer voices. Seen on a
  mic with 31 s of speech in a call: 3 voices, two of them 2 s (noise, echo). On a short
  track, the minimum group size (10% of embeddings) lets these spurious groups through.
  A forced count is never changed.
- **Threads and parallelism**: half the cores (8 at most) while Whisper runs on GPU.
  Measured on server (8 CPU threads): ~18 s for 15 min (52x real time), ~64 s for 31 min (30x),
  about 3 times faster than the old sherpa-onnx pipeline.
- **Session** (`transcribe_session`, local engine): diarization of all tracks starts in the
  background from the start (`native::prefetch_session`, a single thread, `DIAR_QUEUE`), during the transcription
  of the previous tracks. It runs in two steps: `diarize::analyze` (segmentation, embeddings)
  then `Analysis::turns` (clustering, reconstruction). Without a forced total, each track gets its
  turns as soon as its analysis is done. With a total, all tracks are analyzed before the split:
  the first track (the mic) waits for the analyses to finish after its Whisper pass. The track gets
  its turns through `Diar::Pre` (`transcribe_with`, `Prefetch::wait`). A single message per track: a
  failed track is transcribed without speakers, the others continue. If transcription fails earlier, diarization is
  cancelled cleanly between two batches or windows (`cancel`).
- Before, Whisper transcribed the diarization turns: a passage where two turns overlap
  was transcribed twice, under two speakers.
- Do not cut the track into slices diarized in parallel: on a short slice (3 min),
  similar voices passed through the same call codec are confused.

Whisper settings (whisper-rs, whisper.cpp):
- GPU: beam search 5; CPU: greedy `best_of` 5.
- Punctuated `initial_prompt`, in the block language (`prompt_for`): without it, Large v3 drops
  punctuation and capitals. The language is detected before decoding (`lang_detect`) then forced
  during decoding. Language without a planned prompt: no prompt, so no language is biased.
- No flash attention: incompatible with DTW.
- Language: automatic detection per block; a block shorter than 4 s takes the dominant language.
  The UI language never plays a role in transcription.
- Hallucination filter ("Sous-titres réalisés par...") in `is_hallucination`.

### Streaming (`native::Live`, dictation)

Audio is pushed while listening (`push`). Each block is transcribed as soon as it is final;
`finish` transcribes the rest. Wait at the end: one block at most (28 s of speech), whatever the
dictation length.

- Result identical to `transcribe_pcm` on the full audio: same VAD (windows of 512 from the
  start), same `merge` and `pack`, same language votes across blocks, same Whisper settings. Nothing
  is shortened to go faster.
- Pitfall: `decode` keeps **the same `WhisperState`** from one call to the next. The state holds the random
  generator of retries at higher temperature: a fresh state per block changes
  a few words (seen on a 70 s dictation: "je ne sais" became "je sais").
- Measured (Large v3 Turbo, RTX, dictations of 65 to 70 s): identical text, wait at the end from 4 to
  4.7 s reduced to 1.6 to 2.5 s.
- Final block (`take_final`): all but the last. A new turn can only extend the
  last merged turn, so only the last block can change. Test: `live_blocks_match_whole_audio`.
- A dictation with less than 28 s of speech gains nothing: it fits in one block, transcribed at the end.

### Models (`native/models.rs`)

| Model | Size | Chosen when |
|---|---|---|
| Large v3 | 2.9 GB | Never automatically (user choice) |
| Large v3 (compressed) | 1.0 GB | Never automatically (user choice) |
| Large v3 Turbo | 547 MB | Any GPU, or CPU with at least 8 threads and 8 GB of RAM |
| Small | 181 MB | Small configurations |

Turbo is recommended even on a big GPU: Large v3 (32 decoding layers versus 4) transcribes
3 to 5 times slower for very close quality. Measured on 31 min of call (RTX 3080,
Large v3, beam search 5): 465 s of Whisper. Before, Large v3 was chosen from 6 GB of VRAM.

- Downloaded on first use from `huggingface.co/ggerganov/whisper.cpp` to
  `%APPDATA%\com.vocailo.app\models` (`.part` file then rename, cancellable).
- ONNX models (VAD, segmentation, embeddings, 33 MB) are shipped in `src-tauri/resources/models`,
  the benchmark clip in `src-tauri/resources/bench` (declared in the three `tauri*.conf.json`).
- Whisper model lifecycle (`ENGINE` in `native/mod.rs`):
  - loaded on the first transcription (in VRAM if GPU), kept for the next ones;
  - released after 5 min unused (`IDLE_UNLOAD`). A thread started on first load checks
    every 30 s. The delay restarts at the end of each transcription, even on error;
  - never released while in use: transcription running (`ENGINE` lock held) or
    `native::hold()` guard active. Local dictation takes a guard as soon as listening starts and releases it
    after transcription. It also preloads the model (`native::warm`) while
    the user speaks: no cold start at the end;
  - commands `engine_info` (loaded model, GPU or CPU, weight, state, remaining delay, VRAM used
    by the process via DXGI `QueryVideoMemoryInfo`) and `unload_model` (manual unload,
    refused if the model is in use). Shown under "Use the GPU";
  - changing the model or GPU option releases the old one before loading the new one.
- Hardware detection (`hardware.rs`): DXGI (name, dedicated VRAM; less than 1 GB = integrated GPU),
  threads, RAM. `gpu_build` tells whether the exe was compiled with Vulkan.

The Markdown follows the UI language (`l10n.rs`): labels, date format, " :" in
French and ":" elsewhere. It is written on transcription and on speaker rename.

### Statistics and benchmark (`native/stats.rs`)

Measurements stored in `%APPDATA%\com.vocailo.app\stats.json` (300 transcriptions, 100 loads,
last benchmark per model, GPU/CPU and source).

- **Load**: measured in `ensure()` on each real model load (transcription,
  dictation preload, benchmark).
- **Transcription**: `transcribe_pcm` returns a `Timing` alongside the segments. Three steps:
  `decode_ms` (MP3 to PCM, 0 for dictation), `regions_ms` (VAD, plus the wait for diarization
  after Whisper), `whisper_ms`. Their sum stays the real elapsed time.
  The Whisper timer starts once the model is loaded: loading never counts in speeds.
- Speed = seconds of audio / seconds of compute (x real time). Words/s = words produced / seconds
  of compute (`count_words`: one word per CJK character).
- Separated by usage (`Kind`): `session` (recorded in `transcribe_file`), `dictation`
  (`run_engine`, with `latency_ms`: end of listening to text ready, wait and load included).
- Grouping key: (model, effective GPU). A GPU to CPU fallback counts as CPU.
- `transcript.json` keeps `stats` (`RunStats`) for all engines: total duration, audio processed;
  per-step detail and load for the local engine. Shown under the Transcribe button.

Benchmark (`native::bench`, command `benchmark_model`): unloads the engine (refused if in use), loads
the model cold, runs a warm-up pass on the first 5 seconds of the audio, with the same decoding
(beam search on GPU) as the measurement (`warmup()`, duration kept in `warmup_ms`, excluded from speed), then transcribes without diarization. Without warm-up, the first pass
of each model size on GPU prepares the Vulkan computations: Small measured 0.7x instead of 19x. A warm-up on silence with greedy decoding is not enough: the
beam search was still being prepared during the measurement (Small varied from 4x to 19x). Source (`BenchSource`, first 3 minutes at most):
- `sample`: `resources/bench/sample.mp3`, 31 s of "From Rose Petals to Rose Oil" (LibriVox,
  public domain), neutral documentary text in English, LibriVox intro cut;
- `session:<id>`: app track first, otherwise mic;
- `dictation:<id>`: audio of a dictation from the history.

The source key is kept in `Bench.source`. On load, benchmarks in the old format
(11 s clip, session identified by its title) are forgotten. The tested model stays loaded afterwards. Benchmarks do not
count in usage averages, only their load time.

Commands: `model_stats` (summary per model), `clear_stats`, `benchmark_model`.

### Testing without UI

```
cargo run --release --features gpu --example native_smoke -- %APPDATA%\com.vocailo.app\models <track.mp3> [diarize]
```

Diarization of a session alone (without Whisper), voices found per track, forced total or `auto`:

```
cargo run --release --example session_diar -- %APPDATA%\com.vocailo.app\models <total|auto> <piste1.mp3> <piste2.mp3>...
```

Measured (CPU, diarization only): 15 min Discord call, mic 1 voice and Discord 1 voice in auto;
31 min Opera call, mic 1 voice and Opera 2 voices; `mix.mp3` of this call alone (3 people on one
track, close to an in-person meeting): 3 voices (1023 s, 578 s, 33 s).

Streaming dictation compared with single-block transcription (identical text, wait at the end):

```
cargo run --release --features gpu --example native_live -- %APPDATA%\com.vocailo.app\models %APPDATA%\com.vocailo.app\dictation\<id> [model]
```

Performance reference (23 s track): about 37 s on CPU (Turbo), 8 s on RTX 3080 (Large v3).

## Claude (`claude/`)

Optional: each feature appears only when what it needs is installed (`claude_status`, checked when a
session opens). Everything uses the user's own Claude login: Vocailo stores no key.

| Feature | Needs | How |
|---|---|---|
| Summarize button | Claude Code CLI | `claude -p`, writes `summary.md` |
| Discuss button | Claude Desktop, else the CLI | Claude Code session on the recordings folder |
| Access from Claude Desktop (off by default) | Claude Desktop | MCP server `vocailo --mcp`, declared in Claude Desktop's config |

The three share the same files, so a summary made one way is seen by the others.

### Workspace (`claude/workspace.rs`)

The recordings folder is the Claude workspace. Sessions open on it, not on one meeting: Claude
sees every meeting and the root `CLAUDE.md`.

```text
<recordings>/
  CLAUDE.md          layout, conventions, who "Me" is, summary format
  meetings.md        index of transcribed meetings: date, title, folder, length, summary
  <date>/
    transcript.md    source of truth
    summary.md       optional
    notes/           what Claude writes about the meeting
```

- Written by `workspace::sync` after a transcription, a summary, a rename, a deletion, when a
  discussion opens. Only if Claude is installed, and only
  when the content changes.
- `CLAUDE.md` starts with a marker line. If the user removes it, Vocailo no longer touches the file.
- `SUMMARY_FORMAT` (`claude/mod.rs`) is the single description of a summary: CLI prompt,
  `CLAUDE.md` and the `save_summary` tool all use it.

### Summary (`claude::summarize`)

- `claude -p --model claude-sonnet-5-5 --effort low --output-format json --no-session-persistence
  --tools "" --strict-mcp-config`, prompt and `transcript.md` on stdin, no console window.
  Events `summary-start`, `summary-done`, `summary-error`. One run per session, killed after 10 min.
- Written in the meeting's language, never the UI's.
- `--strict-mcp-config` keeps the user's MCP servers out of the context (`docs/gotchas.md`).
- Errors (not logged in, quota): `is_error` and `result` of the JSON answer, otherwise the last stderr line.
- CLI detection (`find_cli`): `PATH`, then `~/.local/bin`, `~/.claude/local`, `%APPDATA%\npm`
  (Windows), `/opt/homebrew/bin`, `/usr/local/bin` (macOS). An app started from the desktop may not
  see a `PATH` changed since login.

### Discussion (`claude::open_chat`)

- First message, in the UI language (it is the user's message): the meeting's title and folder,
  "read summary.md if it exists and transcript.md". The title is reduced to plain characters.
- Claude Desktop (scheme `claude` registered, `/Applications/Claude.app` on macOS):
  `claude://code/new?folder=<recordings>&q=<message>`, opened by the opener plugin. The message is
  pre-filled, not sent. This route is not documented by Anthropic (`docs/gotchas.md`).
- Otherwise the CLI in a new console (Windows), Terminal (macOS) or `x-terminal-emulator` (Linux),
  in the recordings folder, with the message sent.

### MCP server (`claude/mcp.rs`) and access from Claude Desktop (`claude/desktop.rs`)

- `vocailo --mcp` (checked first in `main.rs`): JSON-RPC over stdio, one message per line, no
  window, no Tauri. Reads `recordings_dir`, `language` and `user_name` straight from `settings.json`
  (no `Settings::load`: it would write the file).
- Tools: `list_meetings` (`query` searches titles and transcripts, with an excerpt), `get_meeting`
  (summary then transcript), `save_summary` (writes `summary.md`, then syncs the workspace).
  Meeting id = folder name, checked by `session::dir_of`.
- Access: `claude_desktop_access` setting, **off by default** (it opens every transcript to Claude
  Desktop). Turned on from Settings > Claude or from the chevron next to Discuss.
- On: `mcpServers.vocailo = { command: <running exe>, args: ["--mcp"] }` in
  `claude_desktop_config.json` (`%APPDATA%\Claude\`, also for the Microsoft Store version;
  `~/Library/Application Support/Claude/` on macOS). Claude Desktop reads it only at start: the UI
  says to restart it. A `.mcpb` bundle was rejected: it always needs a confirmation in Claude Desktop.
- Only Vocailo's entry changes; other keys keep their order (`serde_json` `preserve_order`). A file
  that does not parse is never overwritten. Written through a temporary file and a rename.
- Applied at launch (follows the exe if it moved) and by `save_settings`. Its error blocks the save
  only when this setting changed.
- Uninstall: `NSIS_HOOK_PREUNINSTALL` runs `vocailo.exe --mcp-unregister`, except with `/UPDATE`
  (an update uninstalls the previous version first: the entry must stay).
- Test without UI: pipe JSON lines into `vocailo.exe --mcp`.

## Remote service (`transcriber/`)

FastAPI + transformers (Whisper) + pyannote, CUDA and ROCm containers. Optional: used to offload
transcription to a server. The transformers pipeline requires `num_beams=1` and no `chunk_length_s`
(otherwise it hangs). Shared token: `TRANSCRIBER_TOKEN`.
Experimental, never tested with recent versions of the app. Install guide for
users: `transcriber/README.md` (English), mentioned in one line in the READMEs.
