# Known gotchas

Each entry: symptom, cause, fix. Add here any problem that cost time.

## Windows build

**Link failures, duplicate CRT symbols (`/MD` vs `/MT`).** `whisper-rs-sys` and `ort-sys`
(pyke prebuilt binaries) both build with `/MD` (dynamic CRT). Do not enable `+crt-static`
or force `/MT` (the old setting came from `sherpa-rs`, removed). `staticVCRuntime: false` in
`tauri.conf.json`. After changing CRT flags: `cargo clean -p whisper-rs-sys`.

**Unresolved `__imp_EventWriteTransfer`.** Add `advapi32.lib` to the `rustflags`.

**CMake: unknown generator "Visual Studio 18 2026".** Use the CMake shipped with VS (`CMAKE`
variable in `.cargo/config.toml`).

**GPU build: "No CMAKE_C_COMPILER could be found" in `vulkan-shaders-gen`.** Two causes:
missing MSVC environment (run through `scripts/vsenv.mjs`) and path too long (hence `target-dir = C:\cst`).

**`cargo` run with `--manifest-path` from `app/` ignores `.cargo/config.toml`.** Run cargo
from `src-tauri`.

## macOS build

**`Undefined symbols for architecture arm64: "___isPlatformVersionAtLeast"` in release build.**
`whisper-rs-sys` (Metal) and `ort-sys` (CoreML) use `@available(...)`, which depends on
`libclang_rt.osx.a`. In release, `rustc` passes `-nodefaultlibs` to the linker and omits this
runtime. `build.rs` queries `clang --print-resource-dir` and links `lib/darwin/libclang_rt.osx.a`.

## Environment

**`npm install` from WSL breaks native dependencies.** Always go through `cmd.exe`.

**SSH push impossible from WSL.** Use Windows git: `cmd.exe /c "git push"`.

## Interface

**White window at startup.** Native `backgroundColor` in `tauri.conf.json` and inline
loading screen in `index.html`. Commands must be `(async)` so the window does not freeze.

**High CPU while minimized.** WebView2 keeps rendering in a minimized window and wry does not hide it,
so any endless CSS animation keeps running. `sync_webview_visibility` (`lib.rs`) calls `SetIsVisible`
on minimize and restore, and once in `setup` for `--autostart` (no window event is delivered during setup). While minimized, `requestAnimationFrame` stops and timers are throttled:
nothing essential may depend on them in the main window. Endless animations use `transform` and
`opacity`, never `box-shadow`.

**A `disabled` button shows no tooltip.** Put the `title` on a parent element.

## Transcription

**Choppy text without punctuation with Large v3.** Segments merged per speaker (`MERGE_PAUSE`)
and punctuated `initial_prompt`. Since the prompt is in French, the behavior on a 100% English call
is still to be checked.

**Words cut between two speakers.** Attach each token to its region via `t_dtw`, with a slight
bias toward the previous region (`piece_at`).

## Local GPU installer: missing `vulkan-1.dll`, signing error

`tauri.gpu.conf.json` bundles `src-tauri/vulkan/vulkan-1.dll` (ignored by git). Outside a release, it
does not exist: the build fails on `resource path vulkan\vulkan-1.dll doesn't exist`. Copy it from
`C:\Windows\System32\vulkan-1.dll`. Without `TAURI_SIGNING_PRIVATE_KEY`, the build ends with an error
(`no private key`) after producing the installer: it is usable for a local test.
The copied file is read-only: a second `copy /Y` fails (`Access is denied`) and breaks a
`&&` chain. If it is already there, do not copy it again.

## Crash on transcription for others: whisper.cpp built for the build CPU

whisper.cpp enables `GGML_NATIVE` by default: it builds with the instructions of the build machine
CPU. Built on an i5-11600K (AVX-512), the installer crashed outright (illegal instruction) on
the first local transcription on a CPU without AVX-512, even on CPU with the Small model.
`.cargo/config.toml` sets `GGML_NATIVE=OFF` (targets AVX2, FMA, F16C). The `build.rs` of
whisper-rs-sys does not watch the `GGML_*` variables: after changing them,
`cargo clean -p whisper-rs-sys --release` (and without `--release`). Check in
`C:\cst\release\build\whisper-rs-sys-*\out\build\ggml\src\*.vcxproj` that no `GGML_AVX512` remains.

## Auto update: "Insufficient permissions to close Vocailo"

On Windows, the updater plugin starts the NSIS installer then quits the app. If the exit is slow (Whisper model loaded, Vulkan to release), the installer still finds the process exiting. `TerminateProcess` on a process already exiting returns "access denied", hence this message. So `updater.tsx` downloads first, calls `unload_model`, then runs `install()`.

## CI: Git `link.exe` instead of MSVC

On the `windows-latest` runner, `C:\Program Files\Git\usr\bin\link.exe` (coreutils tool) comes before the MSVC `link.exe`, even after `vcvars64.bat`. rustc fails with `/usr/bin/link: extra operand`. The workflow deletes this file before the build.

## Release: notes cut by cmd.exe

`cmd.exe /c "... --notes \"Texte avec espaces\""` from WSL only passes the first word (with its
quote): v0.3.0 shipped with `"Dictation` as notes. Use `--notes-file`. Page already
published: `gh release edit vx.y.z --notes-file notes.md`.

## Claude integration

**A summary costs many times what it should.** `claude -p` loads every MCP server configured by
the user, and their tool definitions go into the context even with `--tools ""`. Keep `--strict-mcp-config`.

**Claude Desktop loses Vocailo after an update.** Claude Desktop keeps `vocailo.exe --mcp`
running, and the installer closes every `vocailo.exe` before replacing it. Restarting Claude
Desktop starts the server again: the exe path does not change.

**Claude Desktop does not see Vocailo's MCP server.** Recent Windows versions read
`%LOCALAPPDATA%\Claude-Data\<package>\claude_desktop_config.json`, not `%APPDATA%\Claude\` (left by
older versions). `desktop.rs` writes to every existing file. Logs: `%LOCALAPPDATA%\Claude\logs\mcp*.log`.

**`claude://code/new` stops working.** The route is not documented by Anthropic (found in
the app's link handler). If a Claude Desktop update breaks it, `open_chat` must fall back to the CLI.

## Opus files cannot be imported

Symphonia 0.5 has no Opus decoder: `.opus` files and Opus inside Ogg, WebM or MKV fail with
"Unsupported codec". Import lists only the formats it can decode.

## Silent loopback on Windows

Process loopback (and endpoint loopback of a virtual card) can return silence without any error while
the app plays: no WASAPI call fails. Only the peak meters (`IAudioMeterInformation`) reveal it. The
capture compares them with what it receives and restarts the stream (`docs/audio-capture.md`, Health
check). Do not remove that check because "the stream works": it does, and records nothing.
