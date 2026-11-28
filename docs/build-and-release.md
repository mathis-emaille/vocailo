# Build et release

## Prérequis (machine de dev Windows)

- Rust (MSVC), Node 20+, Visual Studio 2026 avec C++ (le CMake de VS est utilisé).
- libclang pour bindgen : `py -3.11 -m pip install --target %LOCALAPPDATA%\vocailo-build\libclang libclang`.
- GPU : SDK Vulkan (`winget install KhronosGroup.VulkanSDK`).
- `LIBCLANG_PATH` : `scripts/vsenv.mjs` la pointe sur `%LOCALAPPDATA%\vocailo-build\libclang\clang\native`.
  Pour `cargo` ou `npm run tauri` lancés sans `vsenv.mjs` : `setx LIBCLANG_PATH "%LOCALAPPDATA%\vocailo-build\libclang\clang\native"`.
- `src-tauri/.cargo/config.toml` contient le chemin du CMake de Visual Studio 2026 : à adapter si besoin.

## Builds

| But | Commande (dans `app/`) |
|---|---|
| Dev CPU | `npm run tauri dev` |
| Dev GPU | `npm run dev:gpu` (lance `scripts/vsenv.mjs` : environnement MSVC + SDK Vulkan) |
| Installeur | `npm run tauri build` (ajouter `-- --features gpu` dans `vsenv` pour le GPU) |

- Dossier de build : `C:\cst` (`[build] target-dir`), car les shaders Vulkan de whisper.cpp dépassent
  la limite de 260 caractères des chemins Windows.
- Feature cargo `gpu` = `whisper-rs/vulkan`. L'exe lie `vulkan-1.dll` : sans lui il ne démarre pas
  (VM, machine sans pilote GPU). La release GPU copie donc `System32\vulkan-1.dll` dans
  `src-tauri/vulkan/` (`scripts/bundle-extras.mjs`) et l'installe à côté de l'exe via
  `tauri.gpu.conf.json`. Sans GPU, le loader ne trouve aucun périphérique et l'app passe en CPU.
- L'exe ne dépend que de DLL système : CRT statique partout (voir `docs/gotchas.md`).
- Installeur NSIS d'environ 36 Mo (modèles ONNX inclus, modèles Whisper téléchargés à l'usage).
- Installeur hors ligne (`--offline`) : `ggml-large-v3-turbo-q5_0.bin` (547 Mo) téléchargé une fois
  dans `src-tauri/offline/`, ajouté aux ressources via `tauri.offline.conf.json`. `models::path_of`
  prend le modèle téléchargé en priorité, sinon celui des ressources. Supprimer le modèle dans
  l'app ne touche pas celui de l'installeur.

## Release et mises à jour automatiques

`npm run release -- x.y.z [--notes "..."] [--cpu] [--offline]` :
1. met la version dans `package.json`, `tauri.conf.json`, `Cargo.toml` ;
2. build GPU signée avec `%USERPROFILE%\.tauri\vocailo.key` et son mot de passe
   `vocailo.key.password` (**à sauvegarder tous les deux** : sans eux, plus aucune mise à jour ne
   peut être publiée) ;
3. commit `Chore: release vx.y.z`, tag, push ;
4. publie l'installeur, sa signature et `latest.json` dans les releases du dépôt public
   `mathis-emaille/vocailo`. Avec
   `--offline`, ajoute `Vocailo_x.y.z_x64-offline-setup.exe`, hors auto-update. Fichiers publiés
   rassemblés dans `<target>/release-out/` car les deux installeurs sortent sous le même nom.

L'app interroge `latest.json` 5 s après le lancement puis toutes les 6 h (jamais en dev), propose la
mise à jour dans un bandeau, l'installe en mode passif et redémarre. Clé publique : `plugins.updater`
dans `tauri.conf.json`.
