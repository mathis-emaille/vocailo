---
name: vocailo-build
description: Compiler, lancer, tester ou publier Vocailo depuis WSL (dev CPU ou GPU, tests Rust, tests sans interface de la capture et de la transcription, installeur, release signée). À charger avant toute commande de build, de test ou de release, et pour déboguer une erreur de compilation.
---

# Build, tests et release de Vocailo

Toutes les commandes tournent sous Windows. Depuis WSL :

```bash
cmd.exe /c "cd /d C:\Users\matly\Documents\PROJECTS\ClaudeDiscordRecorder\app && <commande>"
```

Cargo se lance depuis `app\src-tauri`, jamais avec `--manifest-path` (sinon `.cargo/config.toml`
est ignoré). Une commande GPU passe par `node scripts\vsenv.mjs <commande>` (environnement MSVC
et SDK Vulkan). Depuis `src-tauri` : `node ..\scripts\vsenv.mjs <commande>`.

## Vérifier un changement

| Partie touchée | Commande |
|---|---|
| Interface | `npx tsc --noEmit` puis `npm run build` |
| Rust | `cargo check`, `cargo test --lib` (dans `src-tauri`) |
| Capture audio | `cargo run --example probe -- <dossier> 4` |
| Transcription locale | `node ..\scripts\vsenv.mjs cargo run --release --features gpu --example native_smoke -- %APPDATA%\com.vocailo.app\models <piste.mp3> diarize` |

Un enregistrement réel pour tester : un dossier de `C:\Users\matly\Documents\Vocailo\` (`mic1.mp3`, `app2.mp3`).

## Lancer l'app

- `npm run tauri dev` : CPU, rechargement à chaud.
- `npm run dev:gpu` : avec Vulkan. Premier build long (shaders), dossier de build `C:\cst`.

Les commandes longues se lancent en arrière-plan. Ne pas lancer l'app si l'utilisateur l'a déjà
ouverte : demander plutôt un retour visuel.

## Installeur et release

- Installeur local : `node scripts\vsenv.mjs npm run tauri build -- --features gpu`, puis l'exe est dans
  `C:\cst\release\bundle\nsis\`.
- Release publique : `npm run release -- x.y.z --notes "..."`. Le dépôt doit être propre. Le script
  versionne, signe, commite, tague, pousse et publie sur `mathis-emaille/vocailo-releases`.
  Publier est visible de tous les utilisateurs : demander confirmation avant.

## En cas d'échec

Lire `docs/gotchas.md` : CRT `/MD` contre `/MT`, assertion de tas en debug, `MAX_PATH` des shaders
Vulkan, environnement MSVC, libclang. Ajouter tout nouveau piège à ce fichier.
