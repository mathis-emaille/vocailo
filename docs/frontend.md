# Interface (`app/src`)

React 19, TypeScript, Tailwind 4 (tokens de thème dans `styles.css`), `motion` pour les animations,
`lucide-react` pour les icônes. Règles de design et de rédaction : skill `vocailo-ui`.

## Structure

| Fichier | Rôle |
|---|---|
| `main.tsx` | Montage : `ContextMenuProvider`, `TooltipProvider` |
| `App.tsx` | Coquille : barre de titre, navigation (Dictée en premier, vue d'accueil), bandeaux, toasts, écoute des événements, mode PIP |
| `api.ts` | Types et appels aux commandes Rust (source unique côté TS) |
| `views/RecordView.tsx` | Préparation (sources, micro, applications, 5 sessions récentes au format de l'historique de la Dictée, groupées par jour : un clic ouvre la session dans l'onglet Sessions) et écran d'enregistrement |
| `views/SessionsView.tsx` | Liste des sessions, détail, lecteur, transcription, renommage des locuteurs |
| `views/SettingsView.tsx` | Réglages (brouillon local, barre « Enregistrer ») |
| `views/DictationView.tsx` | Dictée. Héros : gros bouton Dicter (`DictateButton`, écoute seul l'événement `dictation` pour ne pas redessiner la liste), état, interrupteur général. Deux panneaux (`Panel`) côte à côte dès `lg` : Raccourcis (`ShortcutRow` : libellé et interrupteur, puis `ShortcutButton` pleine largeur, clic puis combinaison, Échap annule, Suppr retire) et Transcription (moteur et modèle en `FieldBlock`, presse-papiers et effacement en `InlineRow`). Historique : en-tête (recherche, tout effacer), liste par jour (copier, retranscrire, supprimer, clic droit) |
| `views/DictationOverlay.tsx` | Pilule de la fenêtre `dictation` (`index.html#dictation`, monté seul par `main.tsx`) : point rouge, onde et chrono pendant l'écoute, « Transcription » ensuite. Résultat sans texte : la pilule se réduit à une pastille ronde (coche, micro barré, croix) ; seule une erreur reste écrite. Voir `docs/dictation.md` |
| `views/PipView.tsx` | Mini-fenêtre flottante (300 x 48) : bouton, chrono, une jauge courte par piste, retour |
| `components/Confirm.tsx` | `confirm()` : boîte de confirmation au thème (Entrée valide, Échap annule), montée une fois par `<ConfirmHost />` dans `main.tsx`. Remplace `ask()` du plugin dialog |
| `components/Icons.tsx` | `AppIcon` / `TrackIcon` (icône réelle d'une appli, cache par exe, repli sur une initiale ou une icône lucide), `EngineLogo` (logos `simple-icons`, logos noirs éclaircis pour le fond sombre) |
| `components/ExternalEngines.tsx` | Moteurs externes (serveur perso, Deepgram, ElevenLabs, OpenAI) : connexion vérifiée, modèle, tarif, déconnexion. Enregistré tout de suite |
| `localEngine.ts`, `components/LocalEngine.tsx` | État du moteur local, choix et téléchargement des modèles, mémoire du modèle (VRAM, déchargement) |
| `components/ModelStats.tsx` | Stats par modèle (pastilles sous chaque modèle), bouton de benchmark, comparatif de tous les modèles, ligne de mesures d'une transcription (`RunStatsLine`) |
| `updater.tsx` | Mises à jour automatiques (bandeau, vérification manuelle) |
| `windowing.ts` | Passage en mode PIP : taille, toujours au premier plan, effet acrylique (Windows) / HUD (macOS) |
| `theme.ts` | Thème (`dark`, `light`, `blur-dark`, `blur-light`) : attribut `html[data-theme]` et effet de fenêtre (`Acrylic` Windows / `UnderWindowBackground` macOS) |
| `i18n/` | Langues de l'interface (fr, en, es, de) : `t()`, `useT()`, `locale()`, textes dans `i18n/strings/` |
| `splash.ts` + `index.html` | Écran de chargement HTML pur, retiré quand les réglages sont chargés |
| `windowing.ts` | Passage en mode PIP (taille, toujours au premier plan) |

## Composants maison (`components/`)

| Composant | Remplace | Usage |
|---|---|---|
| `Select` | `<select>` | `options: { value, label, hint?, icon?, group? }[]`, `group` ajoute un titre de section quand il change |
| `SpeakerStepper` | `<input type="number">` | nombre de locuteurs : `-`/`+`, saisie libre (1 à 99), vide = auto (0) |
| `ContextMenu` | menu du navigateur | `const menu = useContextMenu(); onContextMenu={(e) => menu(e, items)}` |
| `Tooltip` (`TooltipProvider`, `Info`) | bulle native | tout attribut `title` devient une infobulle au thème ; `<Info>` = icône ⓘ |
| `AudioPlayer` | `<audio controls>` | forme d'onde (commande `waveform`), bande des locuteurs, vitesse, `ref.seek(t)` |
| `ui.tsx` | | `PAGE` et `HERO` (conteneur et héros communs à Enregistrer et Dictée), `Panel` (en-tête : tuile d'icône, titre, ⓘ, action), `IconTile`, `Card`, `Button`, `Toggle`, `Input`, `Field`, `Badge`, `ProgressBar`, `Meter` |

## Conventions

- Les réglages modifiés depuis une vue passent par `updateSettings` (sauvegarde immédiate). Seul
  `SettingsView` utilise un brouillon avec bouton « Enregistrer », sauf les cartes des moteurs
  (local, externes) qui enregistrent tout de suite et recopient leurs champs dans le brouillon.
- Les animations de liste utilisent `layout` et `AnimatePresence` ; les indicateurs partagés
  (onglet actif, session sélectionnée, bouton d'enregistrement) utilisent `layoutId`.
- Un état qui change à chaque image (lecture audio) ne doit pas redessiner de grandes listes :
  arrondir la valeur avant `setState` ou isoler le rendu avec `memo` (voir `AudioPlayer`).
- Pas de `localStorage` pour des données importantes : tout réglage persistant va dans `Settings`
  (Rust `settings.rs` + `api.ts`, avec `#[serde(default)]`).

## Thèmes

- Réglage `theme` (`dark` par défaut), modifiable dans Réglages > Apparence ou par le bouton de
  thème de la barre de titre (menu des 4 thèmes). `App.tsx` appelle `applyTheme` à chaque changement et
  copie la valeur dans `localStorage`, relue par un script d'`index.html` avant le premier rendu.
- `styles.css` définit les variables `--c-*` par thème ; les tokens Tailwind (`bg`, `panel`,
  `panel-2`, `line`, `muted`, `fg`, `accent`, `accent-2`) pointent vers elles.
- Thèmes clairs : l'échelle `zinc` est inversée et les teintes 100 à 400 des couleurs d'état sont
  assombries. Les classes `text-zinc-200`, `text-red-300`... restent donc lisibles sans variante.
- Texte principal : `text-fg`, jamais `text-white`. Voile de survol : `bg-fg/10`, pas `bg-white/10`.
  `text-white` reste réservé au texte posé sur un aplat saturé (dégradé d'accent, bouton rouge).
- Barre de titre (`TitleBar.tsx`) : boutons Windows à droite sous Windows/Linux ; feux tricolores à gauche (grisés hors focus, icônes au survol), titre centré, double-clic pour agrandir et coins arrondis 12 px (`html.mac`) sous macOS.
- Thèmes flous : fenêtre `transparent`, fond semi-opaque, `Effect.Acrylic` (Windows) ou `Effect.UnderWindowBackground` (macOS) posé par `theme.ts`. `exitPip` réapplique l'effet du thème au lieu de l'effacer.
- Verre des thèmes flous (`styles.css`, bloc « Verre ») : les classes `bg-panel*` reçoivent flou,
  saturation, liseré lumineux et reflet. `.ambient` y ajoute des taches de couleur sous le verre.

## Langues

- Réglage `language` (`fr`, `en`, `es`, `de`). Vide au premier lancement : `App.tsx` y écrit la
  langue du système (`systemLang()`, anglais par défaut). Le backend lit le même réglage.
- Un groupe de textes par fichier dans `i18n/strings/`, déclaré avec `defineStrings(fr, { en, es, de })`
  et ajouté à `groups` dans `i18n/index.ts`. TypeScript refuse une langue à qui il manque une clé.
- Dans un composant : `const t = useT()` (le composant se redessine au changement de langue).
  Hors React : `t` importé directement. Variables : `t("cle", { nom })` pour `{nom}`.
  Pluriel : clé `x` et `x_one`, avec `{ n }`.
- Dates et nombres : `locale()` pour `Intl` et `toLocaleString`.
- Aucun texte affiché en dur dans les composants.
