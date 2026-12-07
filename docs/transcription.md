# Transcription

## Principe (`transcribe/mod.rs`)

Chaque piste est transcrite séparément, avec diarisation, puis tout est fusionné par ordre chronologique :
- **piste micro** : une seule voix (ou pas de diarisation) : c'est l'utilisateur (`user_name`,
  sinon « Moi » traduit). Plusieurs voix (`voices`, réunion en présentiel) : rien ne dit laquelle
  est l'utilisateur, toutes deviennent des intervenants, à renommer. Une voix de l'utilisateur
  coupée en deux par erreur se corrige en imposant le nombre total ;
- **pistes d'applications ou système** : « Intervenant 1 », « Intervenant 2 »... La numérotation
  continue d'une piste à l'autre.

Nombre de locuteurs : détecté automatiquement par défaut. L'utilisateur peut imposer le **nombre total
de personnes de la session**, lui compris, toutes pistes confondues, au lancement d'une transcription
(`SpeakerStepper` à côté du bouton, `speakers` de `transcribe_session`, 1 à 99). Il vaut pour cette
transcription seulement. Ce n'est pas un réglage global : le bon nombre change d'une réunion à l'autre.

| Moteur | Effet de `speakers` (total) |
|---|---|
| Local | réparti entre les pistes (`diarize::split_total`), puis nombre exact de groupes forcé dans le dendrogramme AHC de chaque piste. Sans valeur : seuil 0,70 et rattachement des petits groupes. |
| Serveur distant | une piste : `min_speakers` = `max_speakers`. Plusieurs : `max_speakers` = total moins (pistes - 1) (`Count::per_track`) |
| ElevenLabs | `num_speakers` (un maximum pour ElevenLabs), même borne par piste |
| Deepgram, OpenAI | ignoré (champ masqué) |

Répartition du total (moteur local) : une voix reste sur sa piste, chaque piste garde son propre
regroupement (micro et appli passent par des chaînes audio différentes, les comparer fusionnerait
par chaîne). On part du nombre détecté par piste. Trop de voix : on fusionne la paire la plus proche,
toutes pistes confondues (distance de la fusion suivante du dendrogramme). Pas assez : on sépare le
groupe le plus hétérogène (distance de la dernière fusion). Une piste avec de la parole garde au moins
une voix. Test : `total_is_split_between_tracks`.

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
2. régions de parole : Silero VAD v4 (`native/vad.rs`, ONNX Runtime), puis fusion des régions proches (`PAD` 0,2 s, écart max 1 s,
   région max 30 s) ;
3. **mise en blocs** : les régions sont collées dans des blocs de 28 s au plus, séparées par 1 s de
   silence. Whisper encode toujours une fenêtre de 30 s : une passe par bloc au lieu d'une par tour,
   environ 4 fois plus rapide ;
4. Whisper rend chaque mot (jeton) à son instant dans la piste grâce aux horodatages DTW (`t_dtw`) ;
5. pistes de session (micro compris) : **diarisation en parallèle de Whisper** (`native/diarize.rs`, pipeline Rust
   sur ONNX Runtime : segmentation pyannote 3.0 + empreintes 3D-Speaker CAM++ + regroupement AHC par
   centroïdes style pyannote 3.1). Chaque mot reçoit la voix qui parlait à son instant (`speaker_at` :
   le tour le plus court qui le contient, sinon le plus proche). Diarisation en échec : transcription
   sans locuteurs ;
6. regroupement (`group`) : le texte n'est coupé que si le bloc ou la voix change, ou après une
   pause de plus de 1,5 s (`MERGE_PAUSE`).

Diarisation (`native/diarize.rs`, ONNX Runtime CPU) :
- **Modèles à la demande** (`native/models.rs`, `DIAR_ASSETS`) : `segmentation-community-1.onnx` (5,9 Mo) et
  `campplus-voxceleb.onnx` (29,6 Mo) sont téléchargés automatiquement dans `<models_dir>/diarize/` à
  la première transcription locale de session (barre de progression existante). Seul `silero_vad.onnx`
  (630 Ko) reste embarqué dans l'installeur pour que la dictée fonctionne hors ligne immédiatement.
- **Segmentation par lots** : fenêtres de 10 s décalées de 2 s, passées par lots de 16 à pyannote 3.0
  (décodage powerset 7 classes vers 3 locuteurs locaux).
- **Empreintes CAM++ et CMN actif** : banc de filtres Kaldi (80 bandes mel) extrait uniquement sur les
  trames de parole propres (un seul locuteur actif), puis soustraction de la moyenne (CMN) sur ces
  seules trames actives. Évite la dérive due aux silences numériques exacts (`0.0`) des applis VoIP
  (Discord, Teams) qui découpait sinon une seule voix en plusieurs locuteurs.
- **Regroupement AHC style pyannote 3.1** : liaison par centroïdes (`kodama::Method::Centroid`) sur
  empreintes normalisées L2 (seuil 0,70, taille minimale de groupe 12 ramenée à 10 % sur les pistes
  courtes), rattachement des petits groupes au centroïde le plus proche, puis affectation contrainte
  sans doublon par fenêtre et reconstruction exclusive par superposition avec lissage temporel.
- **Dendrogramme calculé une fois par piste** (`Dendro`, gardé dans `Analysis`) : détection
  automatique, répartition d'un total et regroupement final le partagent.
- **Voix trop brèves** (détection automatique seulement) : une voix de moins de 4 s de parole au
  total (`MIN_VOICE_S`) n'est pas une personne. On regroupe avec autant de voix en moins. Vu sur un
  micro de 31 s de parole dans un appel : 3 voix dont deux de 2 s (bruit, écho). Sur une piste
  courte, la taille minimale de groupe (10 % des empreintes) laisse passer ces groupes parasites.
  Un nombre imposé n'est jamais modifié.
- **Threads et parallélisme** : moitié des cœurs (8 au plus) pendant que Whisper tourne sur GPU.
  Mesuré sur serveur (8 threads CPU) : ~18 s pour 15 min (52x temps réel), ~64 s pour 31 min (30x),
  environ 3 fois plus rapide que l'ancien pipeline sherpa-onnx.
- **Session** (`transcribe_session`, moteur local) : la diarisation de toutes les pistes est lancée en
  fond dès le début (`native::prefetch_session`, un seul fil, `DIAR_QUEUE`), pendant la transcription
  des pistes précédentes. Elle se fait en deux temps : `diarize::analyze` (segmentation, empreintes)
  puis `Analysis::turns` (regroupement, reconstruction). Sans total imposé, chaque piste reçoit ses
  tours dès son analyse finie. Avec un total, toutes les pistes sont analysées avant la répartition :
  la première piste (le micro) attend la fin des analyses après son passage Whisper. La piste reçoit
  ses tours par `Diar::Pre` (`transcribe_with`, `Prefetch::wait`). Un seul message par piste : une
  piste en échec est transcrite sans locuteurs, les autres continuent. Si la transcription échoue avant, la diarisation est
  annulée proprement entre deux lots ou fenêtres (`cancel`).
- Avant, Whisper transcrivait les tours de la diarisation : un passage où deux tours se chevauchent
  était transcrit deux fois, sous deux locuteurs.
- Ne pas découper la piste en tranches diarisées en parallèle : sur une tranche courte (3 min), des
  voix proches passées par le même codec d'appel sont confondues.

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
| Large v3 | 2,9 Go | Jamais automatiquement (au choix) |
| Large v3 (compressé) | 1,0 Go | Jamais automatiquement (au choix) |
| Large v3 Turbo | 547 Mo | Tout GPU, ou CPU d'au moins 8 threads avec 8 Go de RAM |
| Small | 181 Mo | Petites configurations |

Turbo est recommandé même sur un gros GPU : Large v3 (32 couches de décodage contre 4) transcrit
3 à 5 fois plus lentement pour une qualité très proche. Mesuré sur 31 min d'appel (RTX 3080,
Large v3, beam search 5) : 465 s de Whisper. Avant, Large v3 était choisi dès 6 Go de VRAM.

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
  `decode_ms` (MP3 vers PCM, 0 pour la dictée), `regions_ms` (VAD, plus l'attente de la diarisation
  après Whisper), `whisper_ms`. Leur somme reste le temps réel écoulé.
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

Diarisation d'une session seule (sans Whisper), voix trouvées par piste, total imposé ou `auto` :

```
cargo run --release --example session_diar -- %APPDATA%\com.vocailo.app\models <total|auto> <piste1.mp3> <piste2.mp3>...
```

Mesuré (CPU, diarisation seule) : appel Discord 15 min, micro 1 voix et Discord 1 voix en auto ;
appel Opera 31 min, micro 1 voix et Opera 2 voix ; `mix.mp3` de cet appel seul (3 personnes sur une
piste, proche d'une réunion en présentiel) : 3 voix (1023 s, 578 s, 33 s).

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
