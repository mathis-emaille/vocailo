# Plan: enregistreur d'appels + transcription

## Décisions
- **Cible** : Windows d'abord (Windows 10 2004+ / 11) ; architecture prête pour macOS (ScreenCaptureKit / Core Audio Taps) et Linux (PipeWire).
- **Enregistrement manuel uniquement**, indicateur visible pendant l'enregistrement.
- **Sources** : micro + liste des applis qui jouent du son (sélection multiple, favoris mémorisés) + option « tout le son du système » en secours.
- **Capture** : WASAPI Process Loopback (par processus et ses enfants) + micro WASAPI. Une piste par source.
- **Sécurité anti-crash** : écriture continue sur disque (WAV mono 16 bits dont l'en-tête est mis à jour chaque seconde + session.json), récupération proposée au redémarrage. Le MP3 final est encodé à l'arrêt.
- **Sorties** : MP3 mixé + pistes séparées conservées pour la transcription.
- **Transcription** : après l'enregistrement. Langue détectée automatiquement, changements de langue et franglais gérés.
  - Le micro est diarisé aussi (réunion en présentiel) : une seule voix est « Moi », plusieurs voix sont toutes des intervenants. Le nombre de locuteurs imposé est un total pour la session.
  - Moteurs (interface commune) :
    1. **Local NVIDIA** : sidecar Python (Whisper large-v3 via transformers + pyannote 3.1 + Silero VAD).
    2. **Serveur perso** : backend FastAPI en Docker sur Linux, ROCm (RX 6900 XT), même chaîne.
    3. **API cloud** : Deepgram Nova-3 `multi` / ElevenLabs Scribe / OpenAI (clé API de l'utilisateur).
- **Format** : transcript **Markdown** (locuteurs renommables, horodatages).

## Stack
- **App** : Tauri 2, cœur Rust (capture `windows` crate, mixage, encodage MP3 via LAME/`mp3lame-encoder`), UI React 19 + TypeScript + Tailwind 4.
- **Transcription** : Python (FastAPI), le même code sert de sidecar local et de serveur distant.

## État (27/11/2026)
- [x] Capture WASAPI (micro, système, par application) : testée sur la machine de dev (Discord, PowerShell).
- [x] Écriture WAV anti-crash + récupération, encodage MP3 (pistes + mix) : testé.
- [x] App Tauri : sources, favoris, VU-mètres, sessions, lecteur, transcription, renommage des locuteurs, réglages.
- [x] Moteurs : service maison (local/distant), Deepgram, ElevenLabs, OpenAI : **non testés en réel** (pas de GPU/clé ici).
- [x] Docker ROCm pour le serveur AMD : **non testé** (à valider sur le serveur).

## Étapes initiales
1. Prototype de capture : lister les processus audio, capturer Discord + micro → WAV. *(point technique à valider en premier)*
2. App Tauri : UI de sélection des sources, enregistrement/arrêt, chronomètre, VU-mètres, récupération après crash, export MP3.
3. Service de transcription (FastAPI) + Dockerfile ROCm + mode local CUDA.
4. Adaptateurs pour les API cloud.
5. Fusion des pistes → Markdown, renommage des locuteurs, historique des sessions.

Voir `ideas.md` pour les pistes futures (bot Discord).

## État (28/11/2026) : moteur local embarqué
- [x] Transcription locale intégrée au binaire (whisper.cpp + ONNX Runtime), plus de Python côté utilisateur.
      Testée en CPU sur un vrai enregistrement (micro + Discord, diarisation) : texte propre, bons locuteurs.
- [x] Détection du matériel (DXGI, cœurs, RAM) → modèle recommandé ; téléchargement au premier usage avec progression/annulation.
- [x] UI : « Sur ce PC » par défaut, bouton « Télécharger le modèle et transcrire », carte Réglages (modèles, GPU), autres moteurs repliés.
- [x] Installeur NSIS ~36 Mo, aucune DLL hors Windows (CRT statique).
- [ ] Build GPU (`--features gpu`) : nécessite le SDK Vulkan sur la machine de build, à valider sur RTX 3080.
- [x] Livrer le loader Vulkan avec l'exe (machines sans pilote GPU).
- [x] Reconnexion quand l'appli capturée est relancée, clés API chiffrées (DPAPI), installeur hors ligne.
- [x] Backend de capture Linux (`pactl`/`parec`) : compilé, non testé.
- [x] Backend macOS (Core Audio + Process Taps 14.2+, Metal, dictée, CI DMG) : écrit, à valider sur un Mac.
