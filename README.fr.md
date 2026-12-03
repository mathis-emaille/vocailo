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
  <b>Dictée vocale gratuite et hors ligne pour Windows.</b><br>
  Appuyez sur un raccourci, parlez, vos mots s'écrivent là où se trouve le curseur, dans n'importe
  quelle application. La reconnaissance vocale tourne sur votre PC avec Whisper : votre voix ne
  quitte jamais votre ordinateur.<br>
  Enregistre aussi vos appels (Discord, Teams, Zoom, Google Meet) et les transcrit par locuteur.
  Sans abonnement, sans compte.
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
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total" alt="Downloads"></a>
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
- **100 % local par défaut** : whisper.cpp et sherpa-onnx sont intégrés à l'application.
  Le GPU est utilisé s'il est disponible (Vulkan : NVIDIA, AMD, Intel), sinon le processeur.
- **Résiste aux plantages** : l'audio est écrit en continu sur le disque. Après un crash,
  l'enregistrement est proposé à la récupération.
- **Suit vos applications** : si l'application enregistrée est fermée puis relancée, la capture reprend.
- **Sorties simples** : un `mix.mp3`, un MP3 par piste et un `transcript.md` avec horodatages et
  locuteurs renommables.
- **Moteurs au choix** : local, votre propre serveur GPU, ou une API cloud (Deepgram, ElevenLabs,
  OpenAI) avec votre clé, stockée chiffrée.

## Installation

Téléchargez l'installeur depuis la [dernière release](https://github.com/mathis-emaille/vocailo/releases/latest).

| Fichier | Taille | Pour qui |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 Mo | Le modèle de transcription est téléchargé au premier usage, choisi selon votre matériel |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 Mo | Machine sans Internet : modèle Whisper Turbo inclus |

Configuration requise : Windows 10 (version 2004) ou Windows 11. L'application se met à jour toute seule.

> [!IMPORTANT]
> Prévenez les participants avant d'enregistrer : la loi de nombreux pays l'impose.
> Utilisez un casque, sinon votre micro capte aussi vos interlocuteurs.

## Comment marche l'enregistrement d'appels

```mermaid
flowchart LR
  A[Micro] --> R[Enregistreur<br>WAV en continu]
  B[Application] --> R
  R --> M[MP3 par piste + mix.mp3]
  M --> T{Moteur}
  T --> L[Local<br>whisper.cpp + diarisation]
  T --> S[Serveur perso]
  T --> C[API cloud]
  L & S & C --> MD[transcript.md]
```

1. **Capture** : sous Windows, le *process loopback* de WASAPI capture uniquement le son d'un
   processus et de ses enfants. Option de secours : tout le son du système.
2. **Écriture** : WAV mono 48 kHz dont l'en-tête est mis à jour chaque seconde. Les pistes restent
   alignées, les silences sont comblés.
3. **Finalisation** : à l'arrêt, encodage MP3 de chaque piste et d'un mix.
4. **Transcription** : détection de la parole, séparation des locuteurs, Whisper, puis fusion
   chronologique de toutes les pistes dans `transcript.md`.

Les sessions sont rangées dans `Documents\Vocailo\<date>\` (dossier modifiable).

## Moteurs de transcription

| Moteur | Où tourne le calcul | Diarisation | Coût |
|---|---|---|---|
| **Sur ce PC** (par défaut) | Votre machine | pyannote 3.0 + WeSpeaker | Gratuit |
| Serveur distant | Votre serveur GPU (NVIDIA ou AMD) | pyannote 3.1 | Gratuit |
| Deepgram | Cloud | Native | Votre clé API |
| ElevenLabs | Cloud | Native | Votre clé API |
| OpenAI | Cloud | Native | Votre clé API (25 Mo max par piste) |

### Sur ce PC

Le modèle est choisi selon le matériel, et modifiable dans les Réglages.

| Matériel | Modèle | Téléchargement |
|---|---|---|
| GPU dédié de 6 Go ou plus | Large v3 | 2,9 Go |
| GPU dédié de 3 à 6 Go | Large v3 (compressé) | 1 Go |
| GPU intégré, petit GPU, ou CPU de 8 threads ou plus | Large v3 Turbo | 547 Mo |
| Petit processeur | Small | 181 Mo |

### Serveur distant (optionnel)

Pour décharger la transcription sur une machine avec un GPU, le dossier [`transcriber/`](transcriber/)
fournit un service Python (FastAPI, Whisper large-v3, pyannote 3.1) protégé par jeton.

1. Créez un jeton de lecture sur [Hugging Face](https://huggingface.co/settings/tokens) et acceptez
   les conditions de [speaker-diarization-3.1](https://huggingface.co/pyannote/speaker-diarization-3.1)
   et [segmentation-3.0](https://huggingface.co/pyannote/segmentation-3.0). Sans ce jeton, la
   transcription fonctionne sans séparation des locuteurs.
2. Configurez le service :

   ```bash
   cd transcriber
   cp .env.example .env   # TRANSCRIBER_TOKEN=$(openssl rand -hex 32), HF_TOKEN=...
   ```

3. Lancez-le selon votre GPU :

   | GPU | Commande |
   |---|---|
   | AMD (ROCm, Linux) | `docker compose up -d --build` |
   | NVIDIA (Linux) | `docker build -f Dockerfile.cuda -t vocailo-transcriber . && docker run -d --gpus all --env-file .env -p 8765:8765 vocailo-transcriber` |
   | NVIDIA (Windows, sans Docker) | `./setup-windows.ps1` puis `./run-local.ps1` |

4. Dans Vocailo : *Réglages > Autres moteurs > Serveur distant*, entrez `http://<serveur>:8765` et
   le jeton, puis « Tester la connexion ».

> [!WARNING]
> Hors réseau local, placez le service derrière un reverse proxy HTTPS ou un VPN : sinon le jeton
> circule en clair.

<details>
<summary>API du service</summary>

```
GET  /v1/health              -> { ok, device, model, loaded, diarization }
POST /v1/jobs  (multipart)   file, diarize, min_speakers?, max_speakers?  -> { id }
GET  /v1/jobs/{id}           -> { status: queued|running|done|error, progress, stage, result?, error? }
     result = { duration, language, segments: [{ start, end, speaker, text, lang }] }
```

</details>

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
| macOS | Pas encore pris en charge |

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
sherpa-onnx. Un installeur hors ligne inclut le modèle : rien n'est téléchargé après l'installation.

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
[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## Licence

Vocailo est sous licence [GNU AGPL-3.0](LICENSE). Vous pouvez l'utiliser, le modifier et le
partager. Toute version modifiée distribuée, ou exploitée comme service en ligne, doit être publiée
sous la même licence avec son code source.

Le nom et le logo Vocailo ne sont pas couverts par cette licence.
