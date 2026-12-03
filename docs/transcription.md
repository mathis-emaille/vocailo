# Transcription

## Principe (`transcribe/mod.rs`)

Chaque piste est transcrite séparément, puis tout est fusionné par ordre chronologique :
- **piste micro** : pas de diarisation, le locuteur est l'utilisateur (`user_name`, sinon « Moi » traduit) ;
- **pistes d'applications ou système** : diarisation (« Intervenant 1 », « Intervenant 2 »...).

Nombre de locuteurs : détecté automatiquement par défaut. L'utilisateur peut imposer un nombre exact
au lancement d'une transcription (`SpeakerStepper` à côté du bouton, `speakers` de `transcribe_session`, 1 à 99). Il vaut
pour cette transcription seulement et pour chaque piste d'application. Ce n'est pas un réglage global :
le bon nombre change d'une réunion à l'autre.

| Moteur | Effet de `speakers` |
|---|---|
| Local | `num_clusters` de sherpa-onnx. Sans valeur : seuil de similarité 0,6. Pas de fourchette possible. |
| Serveur distant | envoyé en `min_speakers` = `max_speakers` à pyannote |
| ElevenLabs | `num_speakers` |
| Deepgram, OpenAI | ignoré (champ masqué) |

Résultat : `.vocailo/transcript.json` (segments, locuteurs renommables) et `transcript.md` à la racine de la session (`markdown.rs`).

## Moteurs

| Moteur | Fichier | Remarque |
|---|---|---|
| `local` (par défaut) | `native/` | Embarqué dans l'exe, hors ligne, rien à installer |
| `remote` | `server.rs` | Client du service Python `transcriber/` (serveur GPU) |
| `deepgram`, `elevenlabs`, `openai` | `cloud.rs` | Clé API de l'utilisateur, coût estimé par `pricing.rs` |

Moteurs externes facultatifs. Un moteur est « connecté » quand ses identifiants sont enregistrés
(`isConnected()` dans `api.ts`). Seuls le local et les moteurs connectés apparaissent dans la liste de
transcription, et le local reste sélectionné par défaut.

`check_engine` fait un vrai appel au service : `/v1/health` (serveur), liste des modèles (Deepgram,
OpenAI), `/v1/user` (ElevenLabs). `check_engine` et `list_models` acceptent un `draft` (réglages non
enregistrés) : l'interface vérifie les identifiants avant de les enregistrer.

`chunks.rs` découpe une piste en tours de parole pour les modèles cloud sans horodatage, et fournit
`decode_mono_16k()` (décodage MP3 vers PCM 16 kHz), réutilisé par le moteur local et la forme d'onde.

## Moteur local (`native/`)

Pipeline de `native::transcribe()` (fichier) et `native::transcribe_pcm()` (audio 16 kHz en mémoire, utilisé par la dictée) :
1. décodage en mono 16 kHz ;
2. régions de parole : diarisation sherpa-onnx (segmentation pyannote 3.0 + empreintes WeSpeaker
   ResNet34), ou Silero VAD si la diarisation est désactivée ou échoue ;
3. fusion des régions proches d'un même locuteur (`PAD` 0,2 s, écart max 1 s, région max 30 s) ;
4. **mise en blocs** : les régions sont collées dans des blocs de 28 s au plus, séparées par 1 s de
   silence. Whisper encode toujours une fenêtre de 30 s : une passe par bloc au lieu d'une par tour,
   environ 4 fois plus rapide ;
5. chaque mot est rendu à sa région d'origine grâce aux horodatages DTW (`t_dtw`). Le texte n'est
   coupé que si le locuteur change ou après une pause de plus de 1,5 s (`MERGE_PAUSE`).

Réglages Whisper (whisper-rs, whisper.cpp) :
- GPU : beam search 5 ; CPU : greedy `best_of` 5.
- `initial_prompt` ponctué, dans la langue du bloc (`prompt_for`) : sans lui, Large v3 omet
  ponctuation et majuscules. La langue est détectée avant le décodage (`lang_detect`) puis imposée
  au décodage. Langue sans amorce prévue : aucune amorce, pour ne biaiser aucune langue.
- Pas de flash attention : incompatible avec DTW.
- Langue : détection automatique par bloc ; un bloc de moins de 4 s reprend la langue dominante.
  La langue de l'interface n'intervient jamais dans la transcription.
- Filtre d'hallucinations (« Sous-titres réalisés par... ») dans `is_hallucination`.

### Au fil de l'eau (`native::Live`, dictée)

L'audio est poussé pendant l'écoute (`push`). Chaque bloc est transcrit dès qu'il est définitif ;
`finish` transcrit le reste. Attente à la fin : un bloc au plus (28 s de parole), quelle que soit la
durée de la dictée.

- Résultat identique à `transcribe_pcm` sur l'audio complet : même VAD (fenêtres de 512 depuis le
  début), mêmes `merge` et `pack`, mêmes votes de langue entre blocs, mêmes réglages Whisper. Rien
  n'est raccourci pour aller plus vite.
- Piège : `decode` garde **le même `WhisperState`** d'un appel à l'autre. L'état porte le générateur
  aléatoire des nouvelles tentatives à température plus haute : un état neuf par bloc change
  quelques mots (vu sur une dictée de 70 s : « je ne sais » devenu « je sais »).
- Mesuré (Large v3 Turbo, RTX, dictées de 65 à 70 s) : texte identique, attente à la fin de 4 à
  4,7 s ramenée à 1,6 à 2,5 s.
- Bloc définitif (`take_final`) : tous sauf le dernier. Un nouveau tour ne peut que prolonger le
  dernier tour fusionné, donc seul le dernier bloc peut changer. Test : `live_blocks_match_whole_audio`.
- Une dictée de moins de 28 s de parole ne gagne rien : elle tient en un bloc, transcrit à la fin.

### Modèles (`native/models.rs`)

| Modèle | Taille | Choisi quand |
|---|---|---|
| Large v3 | 2,9 Go | GPU dédié avec 6 Go de VRAM ou plus |
| Large v3 (compressé) | 1,0 Go | GPU dédié avec 3 Go ou plus |
| Large v3 Turbo | 547 Mo | Autre GPU, ou CPU d'au moins 8 threads avec 8 Go de RAM |
| Small | 181 Mo | Petites configurations |

- Téléchargés au premier usage depuis `huggingface.co/ggerganov/whisper.cpp` vers
  `%APPDATA%\com.vocailo.app\models` (fichier `.part` puis renommage, annulable).
- Les modèles ONNX (VAD, segmentation, empreintes, 33 Mo) sont livrés dans `src-tauri/resources/models`,
  l'extrait de benchmark dans `src-tauri/resources/bench` (déclaré dans les trois `tauri*.conf.json`).
- Cycle de vie du modèle Whisper (`ENGINE` dans `native/mod.rs`) :
  - chargé à la première transcription (en VRAM si GPU), gardé pour les suivantes ;
  - libéré après 5 min sans usage (`IDLE_UNLOAD`). Un thread lancé au premier chargement vérifie
    toutes les 30 s. Le délai repart à la fin de chaque transcription, même en erreur ;
  - jamais libéré pendant un usage : transcription en cours (verrou `ENGINE` tenu) ou garde
    `native::hold()` active. La dictée locale prend une garde dès le début de l'écoute et la rend
    après la transcription. Elle précharge aussi le modèle (`native::warm`) pendant que
    l'utilisateur parle : pas de démarrage à froid à la fin ;
  - commandes `engine_info` (modèle chargé, GPU ou CPU, poids, état, délai restant, VRAM utilisée
    par le processus via DXGI `QueryVideoMemoryInfo`) et `unload_model` (déchargement manuel,
    refusé si le modèle est en cours d'utilisation). Affichés sous « Utiliser le GPU » ;
  - changer de modèle ou d'option GPU libère l'ancien avant de charger le nouveau.
- Détection du matériel (`hardware.rs`) : DXGI (nom, VRAM dédiée ; moins de 1 Go = GPU intégré),
  threads, RAM. `gpu_build` indique si l'exe a été compilé avec Vulkan.

Le Markdown suit la langue de l'interface (`l10n.rs`) : libellés, format de date, " :" en
français et ":" ailleurs. Il est écrit à la transcription et au renommage d'un locuteur.

### Statistiques et benchmark (`native/stats.rs`)

Mesures stockées dans `%APPDATA%\com.vocailo.app\stats.json` (300 transcriptions, 100 chargements,
dernier benchmark par modèle, GPU/CPU et source).

- **Chargement** : mesuré dans `ensure()` à chaque chargement réel du modèle (transcription,
  préchargement de la dictée, benchmark).
- **Transcription** : `transcribe_pcm` renvoie un `Timing` à côté des segments. Trois étapes :
  `decode_ms` (MP3 vers PCM, 0 pour la dictée), `regions_ms` (diarisation ou VAD), `whisper_ms`.
  Le chrono Whisper démarre une fois le modèle chargé : le chargement n'entre jamais dans les vitesses.
- Vitesse = secondes d'audio / secondes de calcul (x temps réel). Mots/s = mots produits / secondes
  de calcul (`count_words` : un mot par caractère CJK).
- Séparées par usage (`Kind`) : `session` (enregistré dans `transcribe_file`), `dictation`
  (`run_engine`, avec `latency_ms` : fin de l'écoute vers texte prêt, attente et chargement compris).
- Clé de regroupement : (modèle, GPU effectif). Un repli GPU vers CPU compte en CPU.
- `transcript.json` garde `stats` (`RunStats`) pour tous les moteurs : durée totale, audio traité ;
  détail par étape et chargement pour le moteur local. Affiché sous le bouton Transcrire.

Benchmark (`native::bench`, commande `benchmark_model`) : décharge le moteur (refusé s'il sert), charge
le modèle à froid, fait une passe de chauffe sur les 5 premières secondes de l'audio, avec le même décodage
(beam search sur GPU) que la mesure (`warmup()`, durée gardée dans `warmup_ms`, exclue de la vitesse), puis transcrit sans diarisation. Sans chauffe, le premier passage
de chaque taille de modèle sur GPU prépare les calculs Vulkan : Small mesurait 0,7x au lieu de 19x. Une chauffe sur du silence en décodage glouton ne suffit pas : le
beam search restait à préparer pendant la mesure (Small variait de 4x à 19x). Source (`BenchSource`, 3 premières minutes au plus) :
- `sample` : `resources/bench/sample.mp3`, 31 s de « From Rose Petals to Rose Oil » (LibriVox,
  domaine public), texte documentaire neutre en anglais, intro LibriVox coupée ;
- `session:<id>` : piste d'application en priorité, sinon micro ;
- `dictation:<id>` : audio d'une dictée de l'historique.

La clé de source est gardée dans `Bench.source`. Au chargement, les benchmarks à l'ancien format
(extrait de 11 s, session repérée par son titre) sont oubliés. Le modèle testé reste chargé ensuite. Les benchmarks ne
comptent pas dans les moyennes d'usage, seulement leur temps de chargement.

Commandes : `model_stats` (résumé par modèle), `clear_stats`, `benchmark_model`.

### Tester sans interface

```
cargo run --release --features gpu --example native_smoke -- %APPDATA%\com.vocailo.app\models <piste.mp3> [diarize]
```

Dictée au fil de l'eau comparée à la transcription d'un bloc (texte identique, attente à la fin) :

```
cargo run --release --features gpu --example native_live -- %APPDATA%\com.vocailo.app\models %APPDATA%\com.vocailo.app\dictation\<id> [modèle]
```

Repère de performance (piste de 23 s) : environ 37 s sur CPU (Turbo), 8 s sur RTX 3080 (Large v3).

## Service distant (`transcriber/`)

FastAPI + transformers (Whisper) + pyannote, conteneurs CUDA et ROCm. Facultatif : sert à déporter la
transcription sur un serveur. Le pipeline transformers exige `num_beams=1` et pas de `chunk_length_s`
(sinon blocage). Jeton partagé : `TRANSCRIBER_TOKEN`.
Expérimental, jamais testé avec les versions récentes de l'app. Guide d'installation pour les
utilisateurs : `transcriber/README.md` (anglais), cité en une ligne dans les README.
