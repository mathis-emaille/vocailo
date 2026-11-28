<p align="center">
  <img src="docs/assets/header.fr.svg" alt="Vocailo : enregistrement multipiste et transcription" width="100%">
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
  Enregistrez vos appels piste par piste, puis obtenez une transcription par locuteur.<br>
  En local, sans abonnement, sans que l'audio quitte votre machine.
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest">Télécharger</a> ·
  <a href="#fonctionnalités">Fonctionnalités</a> ·
  <a href="#compiler-depuis-les-sources">Compiler</a> ·
  <a href="docs/">Documentation</a> ·
  <a href="#soutenir">Soutenir</a>
</p>

<p align="center">
  <a href="https://paypal.me/MathisEma"><img src="https://img.shields.io/badge/PayPal-Soutenir%20le%20projet-00457C?logo=paypal&logoColor=white" alt="Soutenir sur PayPal"></a>
</p>

---

## Fonctionnalités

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
- **Dictée partout** : un raccourci global (maintenir ou appuyer une fois), vous parlez, le texte est
  collé là où se trouve le curseur, dans n'importe quelle application. Historique local, effacé
  automatiquement (3 jours par défaut).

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

## Comment ça marche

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
