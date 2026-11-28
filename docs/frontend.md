# Interface (`app/src`)

React 19, TypeScript, Tailwind 4 (tokens de thème dans `styles.css`), `motion` pour les animations,
`lucide-react` pour les icônes. Règles de design et de rédaction : skill `vocailo-ui`.

## Structure

| Fichier | Rôle |
|---|---|
| `main.tsx` | Montage : `ContextMenuProvider`, `TooltipProvider` |
| `App.tsx` | Coquille : barre de titre, navigation, bandeaux, toasts, écoute des événements, mode PIP |
| `api.ts` | Types et appels aux commandes Rust (source unique côté TS) |
| `views/RecordView.tsx` | Préparation (sources, micro, applications) et écran d'enregistrement |
| `views/SessionsView.tsx` | Liste des sessions, détail, lecteur, transcription, renommage des locuteurs |
| `views/SettingsView.tsx` | Réglages (brouillon local, barre « Enregistrer ») |
| `views/PipView.tsx` | Mini-fenêtre flottante pendant l'enregistrement |
| `localEngine.ts`, `components/LocalEngine.tsx` | État du moteur local, choix et téléchargement des modèles |
| `updater.tsx` | Mises à jour automatiques (bandeau, vérification manuelle) |
| `sfx.ts` | Sons d'interface synthétisés (Web Audio), coupables dans les réglages |
| `splash.ts` + `index.html` | Écran de chargement HTML pur, retiré quand les réglages sont chargés |
| `windowing.ts` | Passage en mode PIP (taille, toujours au premier plan) |

## Composants maison (`components/`)

| Composant | Remplace | Usage |
|---|---|---|
| `Select` | `<select>` | `options: { value, label, hint? }[]` |
| `ContextMenu` | menu du navigateur | `const menu = useContextMenu(); onContextMenu={(e) => menu(e, items)}` |
| `Tooltip` (`TooltipProvider`, `Info`) | bulle native | tout attribut `title` devient une infobulle au thème ; `<Info>` = icône ⓘ |
| `AudioPlayer` | `<audio controls>` | forme d'onde (commande `waveform`), bande des locuteurs, vitesse, `ref.seek(t)` |
| `ui.tsx` | | `Card`, `Button`, `Toggle`, `Input`, `Field`, `Badge`, `ProgressBar`, `Meter` |

## Conventions

- Les réglages modifiés depuis une vue passent par `updateSettings` (sauvegarde immédiate). Seul
  `SettingsView` utilise un brouillon avec bouton « Enregistrer ».
- Les animations de liste utilisent `layout` et `AnimatePresence` ; les indicateurs partagés
  (onglet actif, session sélectionnée, bouton d'enregistrement) utilisent `layoutId`.
- Un état qui change à chaque image (lecture audio) ne doit pas redessiner de grandes listes :
  arrondir la valeur avant `setState` ou isoler le rendu avec `memo` (voir `AudioPlayer`).
- Pas de `localStorage` pour des données importantes : tout réglage persistant va dans `Settings`
  (Rust `settings.rs` + `api.ts`, avec `#[serde(default)]`).
