# Capture et enregistrement

## Capture (`src-tauri/src/audio/`)

`audio/mod.rs` définit l'interface commune. `windows.rs` (WASAPI), `macos.rs` (Core Audio + Process
Taps) et `linux.rs` (PulseAudio / PipeWire) l'implémentent ; `unsupported.rs` sert de repli ailleurs.

| Source | Technique WASAPI |
|---|---|
| Micro | Client de capture partagé |
| Tout le système | Loopback du périphérique de sortie par défaut |
| Une application | Process loopback (Windows 10 2004+) : le processus et ses enfants, donc Discord et ses sous-processus |

- Sortie de `capture_loop()` : blocs mono f32 à 48 kHz, horodatés.
- `list_apps()` ne liste que les processus ayant une session audio. Une application silencieuse peut
  donc ne pas apparaître : l'interface affiche les favoris absents en grisé.
- Relance de l'application : le process loopback est lié à un pid. `capture_loop()` vérifie toutes
  les 2 s (`WATCH_EVERY`) que le pid existe encore, sinon rouvre le flux sur la nouvelle instance.
  La piste contient du silence pendant l'absence. Une erreur de flux d'application déclenche aussi
  une reconnexion au lieu d'arrêter la piste.

### macOS (`macos.rs` + `src/macos/bridge.m`)

Passe par Core Audio et Core Audio Process Taps (macOS 14.2+), via un pont Objective-C (`bridge.m`,
compilé par `build.rs` avec `cc`). Aucun pilote virtuel nécessaire.

| Source | Technique Core Audio |
|---|---|
| Micro | Périphérique d'entrée Core Audio (`AudioDeviceCreateIOProcID`), rééchantillonné en mono f32 48 kHz si besoin |
| Tout le système | `CATapDescription` global excluant les processus de Vocailo, encapsulé dans un périphérique agrégé privé |
| Une application | `CATapDescription` mixant tous les processus Core Audio de l'appli (y compris ses helpers Electron / navigateur) |

- Clé d'application : bundle ID en minuscules (`com.hnc.discord`, etc.), résolu en remontant la
  hiérarchie de processus jusqu'à l'application `.app` propriétaire.
- Surveillance toutes les 2 s (`WATCH_EVERY`) : une empreinte des objets processus Core Audio permet
  de rouvrir le tap si l'application redémarre ou lance un nouveau helper audio.
- Permissions : `NSMicrophoneUsageDescription` et `NSAudioCaptureUsageDescription` dans
  `src-tauri/Info.plist`.

### Linux (`linux.rs`)

Passe par `pactl` et `parec` (paquet `pulseaudio-utils`, fonctionne aussi avec `pipewire-pulse`) :
aucune dépendance de compilation. `parec` sort directement du float mono 48 kHz.

| Source | Commande |
|---|---|
| Micro | `parec -d <source>` (`@DEFAULT_SOURCE@` par défaut) |
| Tout le système | `parec -d @DEFAULT_MONITOR@` |
| Une application | `parec --monitor-stream=<index du sink-input>` |

- Clé d'application : `application.process.binary` (sans `.exe`), lue dans `pactl -f json list sink-inputs`.
- Une application avec plusieurs flux (navigateur) : seul le premier flux actif est capturé.
- Même surveillance toutes les 2 s : si le flux disparaît, on suit le nouveau.
- Non testé sur une vraie machine Linux (seulement compilé). L'app entière n'a pas encore de build Linux.

## Enregistrement (`recorder.rs`)

Deux threads par piste :
1. **Capture** : envoie les blocs horodatés.
2. **Écriture** : WAV mono 16 bits 48 kHz, en-tête mis à jour chaque seconde. Un crash fait perdre
   au plus une seconde.

Synchronisation : le loopback ne livre rien quand l'application se tait. L'écrivain compare l'heure
d'arrivée de chaque bloc au nombre d'échantillons écrits et comble les trous de plus de 100 ms avec
du silence. Toutes les pistes restent alignées sur l'horloge de l'enregistrement.

Le niveau (VU-mètre) de chaque piste est exposé via `record_status`, interrogé toutes les 120 ms par
l'interface.

## Finalisation (`finalize.rs`)

À l'arrêt, ou lors d'une récupération après crash, en streaming pour ne pas charger des heures
d'audio en mémoire :
1. réparation des en-têtes WAV ;
2. un MP3 par piste, à côté de son WAV dans le dossier de la source (utilisé par la transcription) ;
3. `mix.mp3` à la racine de la session, le mélange de toutes les pistes, au débit réglé (`mix_bitrate`) ;
4. suppression des WAV, sauf si `keep_wav`.

## Tester sans interface

`cargo run --example probe -- <dossier> [secondes]` (dans `src-tauri`) liste les sources, enregistre et finalise : utile pour
valider la capture après une modification de `audio/` ou `recorder.rs`.
