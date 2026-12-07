---
name: vocailo-build
description: Build, run, test or release Vocailo from WSL (CPU or GPU dev, Rust tests, headless capture and transcription tests, installer, signed release). Load before any build, test or release command, or to debug a compile error.
---

# Build, tests and release

Every command runs on Windows. From WSL:

```bash
cmd.exe /c "cd /d <repo>\app && <command>"
```

Run cargo from `app\src-tauri`, never with `--manifest-path` (otherwise `.cargo/config.toml` is ignored). GPU commands go through `node scripts\vsenv.mjs <command>` (MSVC environment and Vulkan SDK). From `src-tauri`: `node ..\scripts\vsenv.mjs <command>`.

## Check a change

| Area | Command |
|---|---|
| UI | `npx tsc --noEmit` then `npm run build` |
| Rust | `cargo check`, `cargo test --lib` (in `src-tauri`) |
| Audio capture | `cargo run --example probe -- <folder> 4` |
| Local transcription | `node ..\scripts\vsenv.mjs cargo run --release --features gpu --example native_smoke -- %APPDATA%\com.vocailo.app\models <track.mp3> diarize` |
| Live dictation | `node ..\scripts\vsenv.mjs cargo run --release --features gpu --example native_live -- %APPDATA%\com.vocailo.app\models %APPDATA%\com.vocailo.app\dictation\<id> [model]` |

A real recording to test with: a folder in `%USERPROFILE%\Documents\Vocailo\` (`mic1.mp3`, `app2.mp3`).

## Run the app

- `npm run tauri dev`: CPU, hot reload.
- `npm run dev:gpu`: with Vulkan. First build is long (shaders), build folder `C:\cst`.

Run long commands in the background. Do not start the app if the user already has it open: ask for visual feedback instead.

## Installer and release

- Local installer: copy `C:\Windows\System32\vulkan-1.dll` to `src-tauri\vulkan\` (if it is already there, do not copy again: the file is read-only, `copy` fails and breaks a `&&` chain), then `node scripts\vsenv.mjs npm run tauri build -- --features gpu --config src-tauri/tauri.gpu.conf.json`. The exe is in `C:\cst\release\bundle\nsis\`. The final `no private key` error (update signing) does not affect the installer.
- Public release: `npm run release -- x.y.z --notes "..."` from `main`, clean tree. The script bumps, commits, tags and pushes. GitHub CI builds, signs and publishes after approval (details: `docs/build-and-release.md`). Publishing reaches every user: ask for confirmation first.

## On failure

Read `docs/gotchas.md`: `/MD` vs `/MT` CRT, debug heap assertion, Vulkan shader `MAX_PATH`, MSVC environment, libclang. Add any new pitfall there.
