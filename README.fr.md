<p align="center">
  <img src="docs/assets/header.fr.svg" alt="Vocailo : dictée vocale gratuite et hors ligne, et transcription d'appels pour Windows, avec Whisper" width="100%">
</p>

<h1 align="center">Vocailo</h1>

<p align="center">
  <a href="README.md">English</a> ·
  <b>Français</b> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b>Dictée vocale gratuite pour Windows, 100 % locale.</b><br>
  Appuyez sur un raccourci, parlez, vos mots s'écrivent là où se trouve le curseur, dans n'importe
  quelle application. La reconnaissance vocale tourne entièrement sur votre PC avec Whisper, même
  hors ligne : votre voix ne quitte jamais votre ordinateur.<br>
  Enregistre aussi vos appels (Discord, Teams, Zoom, Google Meet) et les transcrit par locuteur,
  tout aussi localement. Sans abonnement, sans compte.
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest">Télécharger</a> ·
  <a href="#dictée-vocale">Dictée</a> ·
  <a href="#enregistrement-dappels">Appels</a> ·
  <a href="#compiler-depuis-les-sources">Compiler</a> ·
  <a href="docs/">Documentation</a> ·
  <a href="#soutenir">Soutenir</a>
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest"><img src="https://img.shields.io/github/v/release/mathis-emaille/vocailo?label=release" alt="Latest release"></a>
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total?cacheSeconds=600" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License AGPL-3.0"></a>
  <a href="https://paypal.me/MathisEma"><img src="https://img.shields.io/badge/PayPal-Soutenir%20le%20projet-00457C?logo=paypal&logoColor=white" alt="Soutenir sur PayPal"></a>
</p>

---

## Dictée vocale

Écrivez vos mails, messages, documents ou prompts à la voix, dans n'importe quelle application Windows.

- **Partout** : appuyez sur le raccourci, parlez, le texte est collé là où se trouve le curseur :
  navigateur, Slack, Word, VS Code, ChatGPT...
- **Deux raccourcis** : maintenez `Ctrl+Shift+Space` pendant que vous parlez, ou appuyez une fois
  sur `Ctrl+Alt+Space` pour commencer et une fois pour finir. `Échap` annule. Les deux sont
  modifiables.
- **Texte instantané** : Vocailo transcrit pendant que vous parlez, le texte arrive dès que vous
  vous arrêtez, même après plusieurs minutes de dictée.
- **Privé** : la reconnaissance vocale tourne sur votre PC. Votre voix n'est jamais envoyée en
  ligne, et rien n'est facturé à la minute.
- **Précis** : Whisper suit un débit rapide, ponctue et comprend une centaine de langues, détectées
  automatiquement, même mélangées dans une phrase.
- **Toujours prêt** : Vocailo se lance avec Windows, réduit. Désactivable.
- **Historique local** : vos dernières dictées restent sur votre PC, prêtes à être recopiées, et
  sont effacées automatiquement (après 3 jours par défaut).

## Enregistrement d'appels

Enregistrez un appel et obtenez une transcription qui montre qui a dit quoi.

- **Une piste par source** : votre micro et le son d'applications précises (Discord, Teams, Zoom,
  navigateur...) sont enregistrés séparément, sans câble audio virtuel.
- **Transcription par locuteur** : votre piste est attribuée à « Moi », les autres voix sont
  séparées automatiquement (diarisation). Langue détectée, franglais compris.
- **100 % local par défaut** : whisper.cpp et ONNX Runtime sont intégrés à l'application.
  Le GPU est utilisé s'il est disponible (Vulkan : NVIDIA, AMD, Intel), sinon le processeur.
- **Résiste aux plantages** : l'audio est écrit en continu sur le disque. Après un crash,
  l'enregistrement est proposé à la récupération.
- **Suit vos applications** : si l'application enregistrée est fermée puis relancée, la capture reprend.
- **Import de fichiers** : un fichier audio ou vidéo (MP3, WAV, M4A, FLAC, OGG, MP4, MKV...) devient
  une session, transcrite comme un enregistrement.
- **Sorties simples** : un `mix.mp3`, un MP3 par piste et un `transcript.md` avec horodatages et
  locuteurs renommables.
- **Moteurs au choix** : local, ou une API cloud (Deepgram, ElevenLabs, OpenAI) avec votre clé,
  stockée chiffrée.

Les sessions sont rangées dans `Documents\Vocailo\<date>\` (dossier modifiable).

## Installation

Téléchargez l'installeur depuis la [dernière release](https://github.com/mathis-emaille/vocailo/releases/latest).

| Fichier | Taille | Pour qui |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 Mo | Windows : le modèle de transcription est téléchargé au premier usage, choisi selon votre matériel |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 Mo | Windows sans Internet : modèle Whisper Turbo et diarisation inclus |
| `Vocailo_x.y.z_aarch64.dmg` | ~30 Mo | macOS (Apple Silicon) : GPU Metal activé, modèles téléchargés au premier usage |
| `Vocailo_x.y.z_aarch64-offline.dmg` | ~600 Mo | macOS sans Internet : modèle Whisper Turbo et diarisation inclus |

Configuration requise : Windows 10 (version 2004) / Windows 11, ou macOS 14.2+ (Apple Silicon). L'application se met à jour toute seule.
Sous macOS (build non signée) : lancer une fois `xattr -cr /Applications/Vocailo.app` après copie dans Applications, et autoriser Micro, Enregistrement audio système et Accessibilité (collage auto).

> [!IMPORTANT]
> Prévenez les participants avant d'enregistrer : la loi de nombreux pays l'impose.
> Utilisez un casque, sinon votre micro capte aussi vos interlocuteurs.

## Moteurs de transcription

| Moteur | Où tourne le calcul | Diarisation | Coût |
|---|---|---|---|
| **Sur ce PC** (par défaut) | Votre machine | pyannote 3.0 + WeSpeaker | Gratuit |
| Deepgram | Cloud | Native | Votre clé API |
| ElevenLabs | Cloud | Native | Votre clé API |
| OpenAI | Cloud | Native | Votre clé API (25 Mo max par piste) |

Expérimental : la transcription peut aussi tourner sur votre propre serveur GPU ([installation](transcriber/README.md), en anglais).

### Sur ce PC

Le modèle est choisi selon le matériel, et modifiable dans les Réglages.

| Matériel | Modèle | Téléchargement |
|---|---|---|
| GPU dédié de 6 Go ou plus | Large v3 | 2,9 Go |
| GPU dédié de 3 à 6 Go | Large v3 (compressé) | 1 Go |
| GPU intégré, petit GPU, ou CPU de 8 threads ou plus | Large v3 Turbo | 547 Mo |
| Petit processeur | Small | 181 Mo |

## Compiler depuis les sources

```
app/          Application de bureau (Tauri 2 : Rust + React, TypeScript, Tailwind)
transcriber/  Service de transcription optionnel (Python, FastAPI)
docs/         Documentation technique
```

Prérequis (Windows) : Rust (toolchain MSVC), Node 20+, Visual Studio avec les outils C++, et libclang
pour bindgen. Pour la build GPU : le [SDK Vulkan](https://vulkan.lunarg.com/sdk/home).
Les chemins propres à votre machine se règlent dans `app/src-tauri/.cargo/config.toml`.

```powershell
cd app
npm install
npm run tauri dev     # développement, CPU
npm run dev:gpu       # développement, GPU (Vulkan)
npm run tauri build   # installeur NSIS
```

Détails, tests sans interface et pièges connus : [`docs/build-and-release.md`](docs/build-and-release.md)
et [`docs/gotchas.md`](docs/gotchas.md).

## Plateformes

| Système | État |
|---|---|
| Windows 10 2004+ / 11 | Pris en charge |
| Linux (PulseAudio, PipeWire) | Capture écrite, pas encore de build ni de test |
| macOS 14.2+ (Apple Silicon) | Pris en charge (Core Audio Process Taps, GPU Metal, DMG) |

## FAQ

### Est-ce une alternative gratuite à Wispr Flow ou à la saisie vocale de Windows ?

Oui. Comme Wispr Flow, Vocailo permet de dicter dans n'importe quelle application, mais la
reconnaissance vocale tourne sur votre PC : gratuite, hors ligne, et votre voix n'est jamais envoyée
à un serveur. Contrairement à la saisie vocale de Windows (Win+H), il fonctionne entièrement hors
ligne avec Whisper et comprend une centaine de langues.

### Vocailo est-il gratuit ?

Oui. Vocailo est gratuit et open source (AGPL-3.0), sans compte, sans abonnement et sans limite d'usage.

### Fonctionne-t-il hors ligne ?

Oui. La dictée, la transcription et la séparation des locuteurs tournent sur votre PC avec whisper.cpp et
ONNX Runtime. Un installeur hors ligne inclut les modèles : rien n'est téléchargé après l'installation.

### Peut-il enregistrer les appels Discord, Teams, Zoom ou Google Meet ?

Oui. Vocailo capte le son de n'importe quelle application Windows, sans câble audio virtuel ni bot
dans l'appel. Votre micro et chaque application vont sur des pistes séparées.

### Quelles langues sont prises en charge ?

Toutes celles de Whisper (une centaine), détectées automatiquement, y compris les appels qui
mélangent plusieurs langues.

### Est-ce une alternative à Otter, Fireflies ou Krisp ?

Pour enregistrer et transcrire des appels, oui, avec une différence : tout reste sur votre machine.

### Mes données sont-elles collectées ?

Seulement de petites statistiques d'usage, désactivables, qui servent uniquement à savoir si l'app
est réellement utilisée. Vocailo envoie deux fois par jour la version de l'app, la langue
de l'interface et un identifiant aléatoire créé à l'installation. Rien sur vos enregistrements, vos
transcriptions ou votre compte, et aucune adresse IP n'est conservée.
Pour les désactiver : Réglages > Statistiques d'usage.

## Contribuer

Les issues et pull requests sont bienvenues. Commencez par [`docs/architecture.md`](docs/architecture.md)
pour la carte du code, et [`docs/ideas.md`](docs/ideas.md) pour les pistes en cours (bot Discord
multipiste, résumé, suppression de l'écho du micro).

## Soutenir

Vocailo est gratuit et open source. S'il vous fait gagner du temps, vous pouvez soutenir son
développement sur [PayPal](https://paypal.me/MathisEma). Merci !

## Remerciements

[whisper.cpp](https://github.com/ggerganov/whisper.cpp) ·
[ONNX Runtime](https://onnxruntime.ai) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## Licence

Vocailo est sous licence [GNU AGPL-3.0](LICENSE). Vous pouvez l'utiliser, le modifier et le
partager. Toute version modifiée distribuée, ou exploitée comme service en ligne, doit être publiée
sous la même licence avec son code source.

Le nom et le logo Vocailo ne sont pas couverts par cette licence.
