# Dictée

Parler, puis le texte est collé là où se trouve le focus (n'importe quelle application).
Code : `app/src-tauri/src/dictation/` (backend), `app/src/views/DictationView.tsx` (réglages et
historique), `app/src/views/DictationOverlay.tsx` (pilule flottante).

## Raccourcis

Raccourcis globaux (`tauri-plugin-global-shortcut`), réenregistrés à chaque `save_settings`, sous verrou (deux sauvegardes rapprochées tournent en parallèle). Un raccourci refusé par Windows (pris par une autre appli, ou identique à l'autre) ne fait pas échouer `save_settings` : il est noté dans `Dictation::conflicts`, émis par `dictation-shortcuts` et lisible par `dictation_shortcut_conflicts`. L'interface l'affiche en rouge sur le champ.

| Réglage | Défaut | Comportement |
|---|---|---|
| `dictation_hold` | `Ctrl+Shift+Space` | Écoute tant que la touche est enfoncée, transcrit et colle au relâchement. Appui bref (< 350 ms) : l'écoute reste verrouillée, un nouvel appui termine |
| `dictation_toggle` | `Ctrl+Alt+Space` | Un appui démarre, le suivant transcrit et colle |
| Échap | | Pendant l'écoute seulement : annule (enregistré puis retiré à chaque dictée) |

Réglages de la dictée : deux panneaux sous le héros de la vue (Raccourcis, et Transcription :
moteur, modèle, presse-papiers, effacement). `dictation_enabled` coupe tous les raccourcis. `dictation_hold_on` et
`dictation_toggle_on` coupent chacun le leur sans perdre la combinaison. Le bouton « Dicter » de la vue fait comme le raccourci
bascule (`dictation_toggle`). Format des raccourcis : celui de `global-hotkey` (`Ctrl+Alt+Space`,
`Super+F9`). Sans modificateur, seules les touches F sont acceptées par l'interface.

Tous les événements de raccourci passent par un seul thread (`worker`) : l'ordre appui / relâchement
reste juste même si l'ouverture du micro prend 100 à 300 ms.

## Déroulé

1. Appui : fenêtre active mémorisée, overlay affiché, micro ouvert (`audio::capture_loop`, micro
   choisi dans les réglages d'enregistrement).
2. Écriture : 48 kHz ramené à 16 kHz (moyenne de 3 échantillons), tranches `part-NNN.wav` de 5 s
   (`PART_SECONDS`), en-tête mis à jour chaque seconde. Un plantage fait perdre au plus 1 s.
   Moteur local : le même audio (relu en 16 bits, comme sur disque) part aussi vers `live_thread`,
   qui transcrit pendant l'écoute avec `native::Live` (voir `docs/transcription.md`). Chaque bloc de
   28 s de parole est transcrit dès qu'il est complet.
3. Fin : moins de 0,4 s = ignoré. Sinon transcription par le moteur `dictation_engine` :
   - `local` : `live_thread` transcrit le dernier bloc et rend le texte. Il ne reste donc qu'un bloc
     à attendre. En cas d'erreur, repli sur `native::transcribe_pcm` sur l'audio relu du disque. Modèle :
     `dictation_local_model` s'il est défini, sinon le modèle des appels (`local_model`). Annulation :
     `live_cancel`, le thread s'arrête sans transcrire la fin ;
   - moteur externe (serveur, Deepgram, ElevenLabs, OpenAI) : l'audio est encodé en
     `audio.mp3` 64 kbps dans le dossier de l'entrée (`finalize::write_mp3`), puis envoyé par
     `transcribe::transcribe_dictation`. Modèle : celui réglé pour ce moteur. Moteur déconnecté :
     l'interface retombe sur `local`.
4. Collage : attente du relâchement des modificateurs (sinon Ctrl+V / Cmd+V devient Ctrl+Alt+V),
   focus rendu à la fenêtre d'origine, texte mis dans le presse-papiers, Ctrl+V (Windows,
   `SendInput`) ou Cmd+V (macOS, `CGEventPost`, permission Accessibilité requise) simulé. Si
   `dictation_restore_clipboard`, l'ancien contenu du presse-papiers (tous ses formats : texte, image,
   fichiers...) est copié avant et remis 700 ms après (Windows : handles GDI ignorés, recréés depuis
   `CF_DIB` ; macOS : `NSPasteboardItem`).
   Collage refusé : le texte reste copié et l'overlay le dit.

Volume : si `dictation_duck` (actif par défaut), le son des applications passe à 20 % pendant
l'écoute et revient à la fin (`os::Duck`). Sous Windows : volume par session (`ISimpleAudioVolume`)
sur toutes les sorties actives (les mélangeurs SteelSeries Sonar, Voicemeeter, AudioRelay, les sons
système et Vocailo sont exclus). Sous macOS : volume principal de la sortie par défaut
(`kAudioHardwareServiceDeviceProperty_VirtualMainVolume`). Un volume changé par l'utilisateur pendant
l'écoute n'est pas remis.

Une seule dictée à la fois : un raccourci pendant une transcription ne démarre rien.

## Overlay

Fenêtre `dictation` créée au démarrage, cachée : transparente, sans bordure, toujours au premier
plan, `focusable(false)`, traversée par les clics (`set_ignore_cursor_events`). Elle charge
`index.html#dictation` ; `main.tsx` n'y monte que `DictationOverlay`. Capability dédiée :
`capabilities/dictation.json` (événements seulement).

Position : sous le curseur de saisie (`GetGUIThreadInfo` sous Windows, `AXUIElement` sous macOS si
Accessibilité est autorisée), sinon centrée au bas de la fenêtre active (Chrome, Electron et la
plupart des applis modernes n'exposent pas leur curseur). Bornée à la zone de travail de l'écran.
Après `show()`, le focus est rendu à la fenêtre cible au cas où.

Événement `dictation` : `phase` parmi `starting`, `listening`, `transcribing`, `done`, `empty`,
`cancelled`, `error`, `hidden`. Pendant l'écoute, une mise à jour toutes les 40 ms avec `level` et
`elapsed` et `mode` vide (garder le mode précédent). `hidden` lance l'animation de sortie, la fenêtre
est masquée 260 ms après. Les sons (`sfx`) sont joués par l'overlay et suivent le réglage `sounds`.

## Historique

`%APPDATA%\com.vocailo.app\dictation\<date-heure-ms>\` : `entry.json` (texte, durée, statut) et les
tranches audio (plus `audio.mp3` si un moteur externe a servi). Statuts : `recording`, `transcribing`, `done`, `failed`. Une entrée `recording` ou
`transcribing` qui n'est pas en cours est marquée `interrupted` : « Transcrire » la reprend depuis
l'audio (`dictation_retry`, sans collage). La lecture des tranches tolère un en-tête WAV non finalisé.

Effacement automatique : `dictation_retention_min` (défaut 3 jours, 0 = jamais), au démarrage, toutes
les 10 minutes et à chaque enregistrement des réglages.

Commandes : `dictation_list`, `dictation_delete`, `dictation_clear`, `dictation_retry`,
`dictation_toggle`, `dictation_cancel`, `dictation_shortcut_conflicts`, `copy_text`. Événement `dictation-history` à chaque changement.

## Limites

- Windows et macOS pour le collage et la position du curseur (Accessibilité requise sous macOS). Ailleurs, le texte est copié.
- Collage dans une appli lancée en administrateur impossible depuis Vocailo non élevé (UIPI).
- Un raccourci déjà pris par une autre appli échoue à l'enregistrement : erreur affichée en toast.
