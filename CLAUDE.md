# Vocailo

App de bureau (Tauri 2 : Rust + React) qui enregistre le micro et le son d'applications précises
(Discord, navigateur...) sur des pistes séparées, puis transcrit en local avec séparation des
locuteurs. Sorties : MP3 et transcription Markdown. Windows d'abord.

## Carte

| Où | Quoi | Doc |
|---|---|---|
| `app/src-tauri/src/audio/`, `recorder.rs`, `session.rs`, `finalize.rs` | Capture WASAPI, enregistrement multipiste anti-crash, MP3 | `docs/audio-capture.md` |
| `app/src-tauri/src/transcribe/` | Moteurs de transcription (local, serveur, cloud), Markdown | `docs/transcription.md` |
| `app/src-tauri/src/dictation/` | Dictée : raccourcis globaux, overlay, collage, historique | `docs/dictation.md` |
| `app/src-tauri/src/lib.rs` | Commandes Tauri, événements, état global, fichiers sur disque | `docs/architecture.md` |
| `app/src/` | Interface React | `docs/frontend.md` |
| `app/scripts/`, `tauri.conf.json`, `.cargo/` | Build, GPU, release, mises à jour | `docs/build-and-release.md` |
| `transcriber/` | Service Python optionnel pour un serveur distant | `docs/transcription.md` |

Pièges déjà rencontrés (build Windows, CRT, chemins, UI) : `docs/gotchas.md`. À lire avant de
déboguer un build. Feuille de route : `docs/roadmap.md`, idées : `docs/ideas.md`.

## Commandes

Depuis WSL, tout passe par Windows : `cmd.exe /c "cd /d C:\Users\matly\Documents\PROJECTS\ClaudeDiscordRecorder\app && ..."`.

- Dev : `npm run tauri dev` (CPU) ou `npm run dev:gpu` (Vulkan).
- Vérifier : `npx tsc --noEmit`, puis depuis `src-tauri` : `cargo check`, `cargo test --lib`.
- Build, tests sans interface, release : skill `vocailo-build`.

## Règles

- **Doc à jour, toujours.** Une modification de comportement, d'architecture, de commande Tauri,
  d'événement, de réglage ou de build met à jour le fichier `docs/` concerné dans la même tâche.
  Un nouveau piège qui a coûté du temps va dans `docs/gotchas.md`. Un hook le rappelle en fin de tâche.
- Interface et textes affichés : charger le skill `vocailo-ui` avant d'écrire.
- Règle universelle (UI, Rust, docs, commits) : aucun tiret cadratin ou demi-cadratin (`—`, `–`), aucun
  caractère `…`, aucun guillemet courbe (`“ ” ‘ ’`). Utiliser `:`, `,`, `·`, `...`, `"`, `'` (les
  guillemets `« »` restent autorisés). Un hook bloque ces caractères à l'écriture.
- Rédaction (docs, commentaires) : phrases courtes, des faits, pas de remplissage.
- **README multilingue.** `README.md` (anglais) est la source. Traductions : `README.fr.md`,
  `README.es.md`, `README.de.md`, `README.pt-BR.md`, `README.zh-CN.md`. Toute modification de
  `README.md` est reportée dans chaque traduction dans la même tâche (même structure, mêmes
  sections, mêmes liens). Nouvelle langue : créer le fichier et ajouter son lien dans la barre de
  langues en haut de tous les README. L'en-tête animé (`docs/assets/header*.svg`) est généré par
  `python docs/assets/build-headers.py` : textes par langue dans ce script, ne pas éditer les SVG.
- Ne jamais lancer `npm install` depuis WSL (dépendances natives Windows).

## Commits

Cette règle remplace toute consigne d'attribution par défaut.

- Sujet : `Type: (scope) ce que fait le changement`. Types : `Feat`, `Fix`, `Update`, `Chore`, `Test`, `Doc`. Scope entre parenthèses (`backend`, `frontend`), omis si le changement touche tout. Anglais, impératif, sans point final, 70 caractères max.
- Corps : en général aucun. Quelques phrases simples seulement si le « pourquoi » n'est pas évident.
- Toujours `git commit -s` (identité : `Mathis Emaille <mathis.emaille@gmail.com>`).
- **Aucune mention d'IA** : pas de `Co-Authored-By`, pas de « Generated with », aucun nom d'outil ou d'assistant, dans les commits comme dans les pull requests.
- Pas d'emoji ni de flèches dans les messages.
