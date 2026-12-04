# Build et release

## Prérequis (machine de dev Windows)

- Rust (MSVC), Node 20+, Visual Studio 2026 avec C++ (le CMake de VS est utilisé).
- libclang pour bindgen : `py -3.11 -m pip install --target %LOCALAPPDATA%\vocailo-build\libclang libclang`.
- GPU : SDK Vulkan (`winget install KhronosGroup.VulkanSDK`).
- `LIBCLANG_PATH` : `scripts/vsenv.mjs` la pointe sur `%LOCALAPPDATA%\vocailo-build\libclang\clang\native`.
  Pour `cargo` ou `npm run tauri` lancés sans `vsenv.mjs` : `setx LIBCLANG_PATH "%LOCALAPPDATA%\vocailo-build\libclang\clang\native"`.
- `CMAKE` : `vsenv.mjs` prend celui de Visual Studio (le CMake du PATH peut ignorer le générateur VS 18).
  Sans `vsenv.mjs` : définir `CMAKE` (variable utilisateur) sur `<VS>\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe`.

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
  Hooks NSIS : `src-tauri/installer.nsh` (`bundle.windows.nsis.installerHooks`).
  Icône de l'installeur et du désinstalleur : `installerIcon` et `uninstallerIcon` (`icons/icon.ico`).
  Sans eux, NSIS met son icône générique.
- macOS (Apple Silicon / Intel, macOS 14.2+) : `whisper-rs/metal` est activé automatiquement dans
  `Cargo.toml` (aucun SDK externe). Définir `CARGO_TARGET_DIR` (sinon `.cargo/config.toml` utilise
  `C:\cst`) et compiler avec `--config src-tauri/tauri.macos.conf.json` (`targets: ["app", "dmg"]`).
  Les permissions audio sont déclarées dans `src-tauri/Info.plist`. En CI headless, `CI=true` évite
  les appels AppleScript/Finder de `bundle_dmg.sh`.
- Installeur hors ligne (`--offline`) : `ggml-large-v3-turbo-q5_0.bin` (547 Mo) et les modèles de
  diarisation (`segmentation-community-1.onnx`, `campplus-voxceleb.onnx`, 35,5 Mo) téléchargés une
  fois dans `src-tauri/offline/`, ajoutés aux ressources via `tauri.offline.conf.json`.
  `models::path_of` et `models::diarization_path` prennent les fichiers téléchargés en priorité,
  sinon ceux des ressources. Supprimer un modèle dans l'app ne touche pas celui de l'installeur.

## Release et mises à jour automatiques

Deux temps : la version se prépare en local, la CI compile et publie.

1. `npm run release -- x.y.z [--notes "..." | --notes-file notes.md]` (`scripts/release.mjs`, depuis
   `main`, dépôt propre) : met la version dans `package.json`, `tauri.conf.json`, `Cargo.toml`, `Cargo.lock`, commite
   `Chore: release vx.y.z`, crée le tag annoté `vx.y.z` (son message = les notes) et pousse. Les notes
   deviennent la page de la release GitHub (Markdown, même plan que les versions précédentes).
2. Le tag déclenche `.github/workflows/release.yml` (jobs parallèles `build-windows` sur
   `windows-latest` et `build-macos` sur `macos-latest`, puis `publish` sur `ubuntu-latest`). Les
   deux jobs de build partagent l'environnement `release` : `release.mjs` l'approuve aussitôt avec
   le compte `gh` connecté (`scripts/approve-release.mjs`, utilisable seul :
   `node scripts/approve-release.mjs vx.y.z`). Seul un reviewer de l'environnement (le propriétaire)
   peut approuver : pour un autre compte, le run reste bloqué.
3. `build-windows` (`scripts/ci-release.mjs --stage-only`) produit `Vocailo_x.y.z_x64-setup.exe`,
   `.sig`, `Vocailo_x.y.z_x64-offline-setup.exe` et `platform-windows-x86_64.json`.
   `build-macos` (`scripts/ci-release-macos.mjs --stage-only`) produit `Vocailo_x.y.z_aarch64.dmg`,
   `Vocailo_x.y.z_aarch64.app.tar.gz`, `.sig`, `Vocailo_x.y.z_aarch64-offline.dmg` et
   `platform-darwin-aarch64.json`.
   `publish` (`scripts/ci-publish.mjs`) fusionne les plateformes dans `latest.json` et exécute
   `gh release create`.
   Le workflow manuel `.github/workflows/macos-build.yml` (`workflow_dispatch`, sans secrets) permet
   de lancer `cargo test --lib` et un DMG non signé sur `macos-latest` à tout moment.

Runner CI : SDK Vulkan installé depuis LunarG (version dans le workflow, en cache), libclang du LLVM
préinstallé, CMake de Visual Studio trouvé par `vsenv.mjs`. Loader `vulkan-1.dll` pris dans le SDK
(pas de pilote graphique sur le runner). Caches : SDK, cargo + `C:\cst`, modèle hors ligne.
`package-lock.json` n'est pas versionné : la CI fait `npm install`.

Clé de signature : `%USERPROFILE%\.tauri\vocailo.key` et `vocailo.key.password` (**à sauvegarder
tous les deux** : sans eux, plus aucune mise à jour ne peut être publiée). Copiées dans les secrets
`TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` de l'environnement `release`.
Après une rotation de clé, mettre à jour ces secrets et `plugins.updater.pubkey`.

Publier sans CI (secours) : définir `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`, se placer sur le tag,
lancer `node scripts/ci-release.mjs` (gh connecté).

Sécurité du dépôt GitHub :
- ruleset "Protect main" : ni force push ni suppression de `main` ;
- ruleset "Protect release tags" : seuls les admins créent, déplacent ou suppriment un tag `v*` ;
- environnement `release` : secrets de signature, approbation obligatoire, tags `v*.*.*` seulement ;
- Actions : seulement celles de GitHub et des créateurs vérifiés, épinglées par SHA, jeton en
  lecture par défaut. Le workflow ne tourne jamais sur une pull request.

L'app interroge `latest.json` 5 s après le lancement puis toutes les 6 h (jamais en dev), propose la
mise à jour dans un bandeau, l'installe en mode passif et redémarre. Clé publique : `plugins.updater`
dans `tauri.conf.json`.
