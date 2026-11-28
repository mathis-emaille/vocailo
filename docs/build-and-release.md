# Build et release

## Prérequis (machine de dev Windows)

- Rust (MSVC), Node 20+, Visual Studio 2026 avec C++ (le CMake de VS est utilisé).
- libclang pour bindgen : `py -3.11 -m pip install --target %LOCALAPPDATA%\vocailo-build\libclang libclang`.
- GPU : SDK Vulkan (`winget install KhronosGroup.VulkanSDK`).
- `src-tauri/.cargo/config.toml` contient des chemins propres à la machine (`LIBCLANG_PATH`, `CMAKE`) :
  à adapter sur une autre machine.

## Builds

| But | Commande (dans `app/`) |
|---|---|
| Dev CPU | `npm run tauri dev` |
| Dev GPU | `npm run dev:gpu` (lance `scripts/vsenv.mjs` : environnement MSVC + SDK Vulkan) |
| Installeur | `npm run tauri build` (ajouter `-- --features gpu` dans `vsenv` pour le GPU) |

- Dossier de build : `C:\cst` (`[build] target-dir`), car les shaders Vulkan de whisper.cpp dépassent
  la limite de 260 caractères des chemins Windows.
- Feature cargo `gpu` = `whisper-rs/vulkan`. Le loader `vulkan-1.dll` est fourni par les pilotes
  graphiques : rien à livrer.
- L'exe ne dépend que de DLL système : CRT statique partout (voir `docs/gotchas.md`).
- Installeur NSIS d'environ 36 Mo (modèles ONNX inclus, modèles Whisper téléchargés à l'usage).

## Release et mises à jour automatiques

`npm run release -- x.y.z [--notes "..."] [--cpu]` :
1. met la version dans `package.json`, `tauri.conf.json`, `Cargo.toml` ;
2. build GPU signée avec `%USERPROFILE%\.tauri\vocailo.key` (**à sauvegarder** : sans elle, plus
   aucune mise à jour ne peut être publiée) ;
3. commit `Chore: release vx.y.z`, tag, push ;
4. publie l'installeur, sa signature et `latest.json` sur le dépôt **public**
   `mathis-emaille/vocailo-releases` (le code reste dans le dépôt privé `vocailo`).

L'app interroge `latest.json` 5 s après le lancement puis toutes les 6 h (jamais en dev), propose la
mise à jour dans un bandeau, l'installe en mode passif et redémarre. Clé publique : `plugins.updater`
dans `tauri.conf.json`.
