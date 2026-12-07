---
paths:
  - "app/src-tauri/**"
---

# Rust backend

- A synchronous command is declared `#[tauri::command(async)]`, otherwise it freezes the window.
- New command: function in `lib.rs`, name in `generate_handler!`, typed call in `app/src/api.ts`. A new event goes in the table of `docs/architecture.md`.
- Long work (encoding, transcription, download): background thread or task, progress through events, never inside the command.
- Always run cargo from `app/src-tauri` (otherwise `.cargo/config.toml` is ignored).
- Build or link error: read `docs/gotchas.md` first.
- After: `cargo check` and `cargo test --lib`, then update `docs/audio-capture.md`, `docs/transcription.md` or `docs/architecture.md`.
