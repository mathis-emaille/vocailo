# Pièges connus

Chaque entrée : symptôme, cause, solution. Ajouter ici tout problème qui a coûté du temps.

## Build Windows

**Liens en échec, symboles CRT en double (`/MD` contre `/MT`).** `whisper-rs-sys` et `ort-sys`
(binaries précompilés pyke) compilent tous deux en `/MD` (CRT dynamique). Ne pas activer `+crt-static`
ni forcer `/MT` (l'ancien réglage venait de `sherpa-rs`, retiré). `staticVCRuntime: false` dans
`tauri.conf.json`. Après un changement de drapeaux CRT : `cargo clean -p whisper-rs-sys`.

**`__imp_EventWriteTransfer` non résolu.** Ajouter `advapi32.lib` aux `rustflags`.

**CMake : générateur « Visual Studio 18 2026 » inconnu.** Utiliser le CMake livré avec VS (variable
`CMAKE` dans `.cargo/config.toml`).

**Build GPU : « No CMAKE_C_COMPILER could be found » dans `vulkan-shaders-gen`.** Deux causes :
environnement MSVC absent (lancer via `scripts/vsenv.mjs`) et chemin trop long (d'où `target-dir = C:\cst`).

**`cargo` lancé avec `--manifest-path` depuis `app/` ignore `.cargo/config.toml`.** Lancer cargo
depuis `src-tauri`.

## Build macOS

**`Undefined symbols for architecture arm64: "___isPlatformVersionAtLeast"` en build release.**
`whisper-rs-sys` (Metal) et `ort-sys` (CoreML) utilisent `@available(...)`, qui dépend de
`libclang_rt.osx.a`. En release, `rustc` passe `-nodefaultlibs` à l'éditeur de liens et omet ce
runtime. `build.rs` interroge `clang --print-resource-dir` et lie `lib/darwin/libclang_rt.osx.a`.

## Environnement

**`npm install` depuis WSL casse les dépendances natives.** Toujours passer par `cmd.exe`.

**Push SSH impossible depuis WSL.** Utiliser le git Windows : `cmd.exe /c "git push"`.

## Interface

**Fenêtre blanche au démarrage.** Fond natif `backgroundColor` dans `tauri.conf.json` et écran de
chargement inline dans `index.html`. Les commandes doivent être `(async)` pour ne pas figer la fenêtre.

**Un bouton `disabled` n'affiche pas d'infobulle.** Mettre le `title` sur un élément parent.

## Transcription

**Texte haché et sans ponctuation avec Large v3.** Fusion des segments par locuteur (`MERGE_PAUSE`)
et `initial_prompt` ponctué. L'amorce étant en français, le comportement sur un appel 100 % anglais
reste à vérifier.

**Mots coupés entre deux locuteurs.** Rattacher chaque jeton à sa région via `t_dtw`, avec un léger
biais vers la région précédente (`piece_at`).

## Installeur local GPU : `vulkan-1.dll` manquant, erreur de signature

`tauri.gpu.conf.json` embarque `src-tauri/vulkan/vulkan-1.dll` (ignoré par git). Hors release, il
n'existe pas : le build échoue sur `resource path vulkan\vulkan-1.dll doesn't exist`. Le copier depuis
`C:\Windows\System32\vulkan-1.dll`. Sans `TAURI_SIGNING_PRIVATE_KEY`, le build finit en erreur
(`no private key`) après avoir produit l'installeur : il est utilisable pour un test local.
Le fichier copié est en lecture seule : un second `copy /Y` échoue (`Access is denied`) et coupe une
chaîne `&&`. S'il est déjà là, ne pas le recopier.

## Crash à la transcription chez les autres : whisper.cpp compilé pour le CPU du build

whisper.cpp active `GGML_NATIVE` par défaut : il compile avec les instructions du CPU de la machine
de build. Construit sur un i5-11600K (AVX-512), l'installeur plantait net (instruction illégale) dès
la première transcription locale sur un CPU sans AVX-512, même sur CPU avec le modèle Small.
`.cargo/config.toml` fixe `GGML_NATIVE=OFF` (cible AVX2, FMA, F16C). Le `build.rs` de
whisper-rs-sys ne surveille pas les variables `GGML_*` : après les avoir changées,
`cargo clean -p whisper-rs-sys --release` (et sans `--release`). Vérifier dans
`C:\cst\release\build\whisper-rs-sys-*\out\build\ggml\src\*.vcxproj` qu'aucun `GGML_AVX512` ne reste.

## Mise à jour auto : "Insufficient permissions to close Vocailo"

Sous Windows, le plugin updater lance l'installeur NSIS puis quitte l'app. Si la sortie est lente (modèle Whisper chargé, Vulkan à libérer), l'installeur trouve encore le processus en train de se terminer. `TerminateProcess` sur un processus déjà en sortie renvoie "accès refusé", d'où ce message. `updater.tsx` télécharge donc d'abord, appelle `unload_model`, puis lance `install()`.

## CI : `link.exe` de Git au lieu de MSVC

Sur le runner `windows-latest`, `C:\Program Files\Git\usr\bin\link.exe` (outil coreutils) passe devant le `link.exe` de MSVC, même après `vcvars64.bat`. rustc échoue avec `/usr/bin/link: extra operand`. Le workflow supprime ce fichier avant le build.

## Release : notes coupées par cmd.exe

`cmd.exe /c "... --notes \"Texte avec espaces\""` depuis WSL ne transmet que le premier mot (avec son
guillemet) : la v0.3.0 est sortie avec `"Dictation` comme notes. Passer par `--notes-file`. Page déjà
publiée : `gh release edit vx.y.z --notes-file notes.md`.
