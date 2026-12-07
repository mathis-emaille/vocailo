# Build and release

## Prerequisites (Windows dev machine)

- Rust (MSVC), Node 20+, Visual Studio 2026 with C++ (the VS CMake is used).
- libclang for bindgen: `py -3.11 -m pip install --target %LOCALAPPDATA%\vocailo-build\libclang libclang`.
- GPU: Vulkan SDK (`winget install KhronosGroup.VulkanSDK`).
- `LIBCLANG_PATH`: `scripts/vsenv.mjs` points it to `%LOCALAPPDATA%\vocailo-build\libclang\clang\native`.
  For `cargo` or `npm run tauri` run without `vsenv.mjs`: `setx LIBCLANG_PATH "%LOCALAPPDATA%\vocailo-build\libclang\clang\native"`.
- `CMAKE`: `vsenv.mjs` takes the Visual Studio one (the CMake in PATH may ignore the VS 18 generator).
  Without `vsenv.mjs`: set `CMAKE` (user variable) to `<VS>\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe`.

## Builds

| Goal | Command (in `app/`) |
|---|---|
| Dev CPU | `npm run tauri dev` |
| Dev GPU | `npm run dev:gpu` (runs `scripts/vsenv.mjs`: MSVC environment + Vulkan SDK) |
| Installer | `npm run tauri build` (add `-- --features gpu` in `vsenv` for GPU) |

- Build folder: `C:\cst` (`[build] target-dir`), because the whisper.cpp Vulkan shaders exceed
  the 260-character Windows path limit.
- Cargo feature `gpu` = `whisper-rs/vulkan`. The exe links `vulkan-1.dll`: without it, it does not start
  (VM, machine without a GPU driver). So the GPU release copies `System32\vulkan-1.dll` into
  `src-tauri/vulkan/` (`scripts/bundle-extras.mjs`) and installs it next to the exe through
  `tauri.gpu.conf.json`. Without a GPU, the loader finds no device and the app falls back to CPU.
- The exe only depends on system DLLs: static CRT everywhere (see `docs/gotchas.md`).
- NSIS installer of about 36 MB (ONNX models included, Whisper models downloaded on use).
  NSIS hooks: `src-tauri/installer.nsh` (`bundle.windows.nsis.installerHooks`).
  Installer and uninstaller icon: `installerIcon` and `uninstallerIcon` (`icons/icon.ico`).
  Without them, NSIS uses its generic icon.
- macOS (Apple Silicon / Intel, macOS 14.2+): `whisper-rs/metal` is enabled automatically in
  `Cargo.toml` (no external SDK). Set `CARGO_TARGET_DIR` (otherwise `.cargo/config.toml` uses
  `C:\cst`) and build with `--config src-tauri/tauri.macos.conf.json` (`targets: ["app", "dmg"]`).
  Audio permissions are declared in `src-tauri/Info.plist`. In headless CI, `CI=true` avoids
  the AppleScript/Finder calls of `bundle_dmg.sh`.
- Offline installer (`--offline`): `ggml-large-v3-turbo-q5_0.bin` (547 MB) and the
  diarization models (`segmentation-community-1.onnx`, `campplus-voxceleb.onnx`, 35.5 MB) downloaded
  once into `src-tauri/offline/`, added to resources through `tauri.offline.conf.json`.
  `models::path_of` and `models::diarization_path` prefer downloaded files,
  otherwise the resource ones. Deleting a model in the app does not touch the installer one.

## Release and automatic updates

Two steps: the version is prepared locally, the CI builds and publishes.

1. `npm run release -- x.y.z [--notes "..." | --notes-file notes.md]` (`scripts/release.mjs`, from
   `main`, clean repo): sets the version in `package.json`, `tauri.conf.json`, `Cargo.toml`, `Cargo.lock`, commits
   `Chore: release vx.y.z`, creates the annotated tag `vx.y.z` (its message = the notes) and pushes. The notes
   become the GitHub release page (Markdown, same outline as previous versions).
2. The tag triggers `.github/workflows/release.yml` (parallel jobs `build-windows` on
   `windows-latest` and `build-macos` on `macos-latest`, then `publish` on `ubuntu-latest`). The
   two build jobs share the `release` environment: `release.mjs` approves it right away with
   the logged-in `gh` account (`scripts/approve-release.mjs`, usable alone:
   `node scripts/approve-release.mjs vx.y.z`). Only an environment reviewer (the owner)
   can approve: for another account, the run stays blocked.
3. `build-windows` (`scripts/ci-release.mjs --stage-only`) produces `Vocailo_x.y.z_x64-setup.exe`,
   `.sig`, `Vocailo_x.y.z_x64-offline-setup.exe` and `platform-windows-x86_64.json`.
   `build-macos` (`scripts/ci-release-macos.mjs --stage-only`) produces `Vocailo_x.y.z_aarch64.dmg`,
   `Vocailo_x.y.z_aarch64.app.tar.gz`, `.sig`, `Vocailo_x.y.z_aarch64-offline.dmg` and
   `platform-darwin-aarch64.json`.
   `publish` (`scripts/ci-publish.mjs`) merges the platforms into `latest.json` and runs
   `gh release create`.
   The manual workflow `.github/workflows/macos-build.yml` (`workflow_dispatch`, no secrets) can
   run `cargo test --lib` and an unsigned DMG on `macos-latest` at any time.

CI runner: Vulkan SDK installed from LunarG (version in the workflow, cached), libclang from the
preinstalled LLVM, Visual Studio CMake found by `vsenv.mjs`. `vulkan-1.dll` loader taken from the SDK
(no graphics driver on the runner). Caches: SDK, cargo + `C:\cst`, offline model.
`package-lock.json` is not versioned: the CI runs `npm install`.

Signing key: `%USERPROFILE%\.tauri\vocailo.key` and `vocailo.key.password` (**back up
both**: without them, no update can be published anymore). Copied into the secrets
`TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` of the `release` environment.
After a key rotation, update these secrets and `plugins.updater.pubkey`.

Publish without CI (fallback): set `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`, check out the tag,
run `node scripts/ci-release.mjs` (gh logged in).

GitHub repo security:
- ruleset "Protect main": no force push and no deletion of `main`;
- ruleset "Protect release tags": only admins create, move or delete a `v*` tag;
- `release` environment: signing secrets, required approval, `v*.*.*` tags only;
- Actions: only GitHub ones and verified creators, pinned by SHA, token
  read-only by default. The workflow never runs on a pull request.

The app checks `latest.json` 5 s after launch then every 6 h (never in dev), offers the
update in a banner, installs it in passive mode and restarts. Public key: `plugins.updater`
in `tauri.conf.json`.
