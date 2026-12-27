# Interface (`app/src`)

React 19, TypeScript, Tailwind 4 (theme tokens in `styles.css`), `motion` for animations,
`lucide-react` for icons. Design and writing rules: skill `vocailo-ui`.

## Structure

| File | Role |
|---|---|
| `main.tsx` | Mounting: `ContextMenuProvider`, `TooltipProvider` |
| `App.tsx` | Shell: title bar, navigation (Dictation first, home view), banners, toasts, event listening, PIP mode |
| `api.ts` | Types and calls to Rust commands (single source on the TS side) |
| `views/RecordView.tsx` | Setup (sources, mic, applications, 5 recent sessions in the Dictation history format, grouped by day: a click opens the session in the Sessions tab) and recording screen |
| `views/SessionsView.tsx` | Session list (Import button and file drop: `docs/audio-capture.md`, Import), detail, player, transcript, speaker renaming. Once transcribed, the engine controls hide behind the retranscribe icon of the card header. With Claude installed: `ClaudePanel` under the player; Summary / Transcript tabs (`Tabs`) in the card header, copy and `.md` follow the open tab |
| `views/SettingsView.tsx` | Settings (local draft, "Save" bar) |
| `views/DictationView.tsx` | Dictation. Hero: big Dictate button (`DictateButton`, listens only to the `dictation` event so the list does not redraw), state, master switch. Two panels (`Panel`) side by side from `lg`: Shortcuts (`ShortcutRow`: label and switch, then full-width `ShortcutButton`, click then key combination, Esc cancels, Del removes) and Transcription (engine and model in `FieldBlock`, clipboard and clearing in `InlineRow`). History: header (search, clear all), list by day (copy, retranscribe, delete, right click) |
| `views/DictationOverlay.tsx` | Pill of the `dictation` window (`index.html#dictation`, mounted alone by `main.tsx`): red dot, wave and timer while listening, "Transcription" after. Result without text: the pill shrinks to a round badge (check, crossed-out mic, cross); only an error stays written. See `docs/dictation.md` |
| `views/PipView.tsx` | Floating mini-window (300 x 48): button, timer, one short meter per track, back |
| `components/Confirm.tsx` | `confirm()`: themed confirmation dialog (Enter confirms, Esc cancels), mounted once by `<ConfirmHost />` in `main.tsx`. Replaces `ask()` from the dialog plugin |
| `components/Icons.tsx` | `AppIcon` / `TrackIcon` (real icon of an app, cache per exe, fallback to an initial or a lucide icon), `EngineLogo` and `ClaudeLogo` (`simple-icons` logos, black logos lightened for the dark background) |
| `components/ExternalEngines.tsx` | External engines (custom server, Deepgram, ElevenLabs, OpenAI): verified connection, model, price, disconnection. Saved right away |
| `localEngine.ts`, `components/LocalEngine.tsx` | Local engine state, model choice and download, model memory (VRAM, unloading) |
| `components/ClaudeCard.tsx` | Settings > Claude: Claude Desktop and Claude Code found or not, access from Claude Desktop (`setDesktopAccess`), AI language |
| `components/ClaudePanel.tsx` | Claude actions of a session in Claude's color (`claude` token in `styles.css`): Summarize, Discuss, access from Claude Desktop |
| `components/ModelStats.tsx` | Stats per model (badges under each model), benchmark button, comparison of all models, measurement line of a transcription (`RunStatsLine`) |
| `updater.tsx` | Automatic updates (banner, manual check) |
| `windowing.ts` | Switch to PIP mode: size, always on top, acrylic effect (Windows) / HUD (macOS) |
| `theme.ts` | Theme (`dark`, `light`, `blur-dark`, `blur-light`): `html[data-theme]` attribute and window effect (`Acrylic` Windows / `UnderWindowBackground` macOS) |
| `i18n/` | Interface languages (fr, en, es, de): `t()`, `useT()`, `locale()`, texts in `i18n/strings/` |
| `splash.ts` + `index.html` | Pure HTML loading screen, removed when settings are loaded |
| `windowing.ts` | Switch to PIP mode (size, always on top) |

## Custom components (`components/`)

| Component | Replaces | Usage |
|---|---|---|
| `Select` | `<select>` | `options: { value, label, hint?, icon?, group? }[]`, `group` adds a section title when it changes |
| `SpeakerStepper` | `<input type="number">` | number of speakers: `-`/`+`, free input (1 to 99), empty = auto (0) |
| `Markdown` | markdown library | small renderer for Claude summaries: headings, paragraphs, lists, bold, italic, code |
| `ContextMenu` | browser menu | `const menu = useContextMenu(); onContextMenu={(e) => menu(e, items)}` |
| `Tooltip` (`TooltipProvider`, `Info`) | native tooltip | every `title` attribute becomes a themed tooltip; `<Info>` = ⓘ icon |
| `AudioPlayer` | `<audio controls>` | waveform (`waveform` command), speaker strip, speed, `ref.seek(t)` |
| `ui.tsx` | | `PAGE` and `HERO` (container and hero shared by Record and Dictation), `Panel` (header: icon tile, title, ⓘ, action), `IconTile`, `Card`, `Button`, `Toggle`, `Input`, `Field`, `Badge`, `ProgressBar`, `Meter` |

## Conventions

- Settings changed from a view go through `updateSettings` (immediate save). Only
  `SettingsView` uses a draft with a "Save" button, except the engine cards
  (local, external) which save right away and copy their fields into the draft.
- List animations use `layout` and `AnimatePresence`; shared indicators
  (active tab, selected session, record button) use `layoutId`.
- A state that changes every frame (audio playback) must not redraw large lists:
  round the value before `setState` or isolate the render with `memo` (see `AudioPlayer`).
- Endless decorative animations stop when the window loses focus: `TitleBar` toggles `html.unfocused`,
  `styles.css` lists the classes to stop. Recording and progress indicators keep moving.
- No `localStorage` for important data: every persistent setting goes into `Settings`
  (Rust `settings.rs` + `api.ts`, with `#[serde(default)]`).

## Themes

- `theme` setting (`dark` by default), changed in Settings > Appearance or with the
  theme button of the title bar (menu of the 4 themes). `App.tsx` calls `applyTheme` on each change and
  copies the value into `localStorage`, read again by an `index.html` script before the first render.
- `styles.css` defines the `--c-*` variables per theme; the Tailwind tokens (`bg`, `panel`,
  `panel-2`, `line`, `muted`, `fg`, `accent`, `accent-2`) point to them.
- Light themes: the `zinc` scale is inverted and shades 100 to 400 of the state colors are
  darkened. So the classes `text-zinc-200`, `text-red-300`... stay readable without a variant.
- Main text: `text-fg`, never `text-white`. Hover overlay: `bg-fg/10`, not `bg-white/10`.
  `text-white` stays reserved for text on a saturated fill (accent gradient, red button).
- Title bar (`TitleBar.tsx`): Windows buttons on the right on Windows/Linux; traffic lights on the left (grayed out without focus, icons on hover), centered title, double-click to maximize and 12 px rounded corners (`html.mac`) on macOS.
- Blur themes: `transparent` window, semi-opaque background, `Effect.Acrylic` (Windows) or `Effect.UnderWindowBackground` (macOS) set by `theme.ts`. `exitPip` reapplies the theme effect instead of clearing it.
- Glass of the blur themes (`styles.css`, "Glass" block): the `bg-panel*` classes get blur,
  saturation, light edge and reflection. `.ambient` adds color spots under the glass.

## Languages

- `language` setting (`fr`, `en`, `es`, `de`). Empty on first launch: `App.tsx` writes the
  system language into it (`systemLang()`, English by default). The backend reads the same setting.
- One text group per file in `i18n/strings/`, declared with `defineStrings(fr, { en, es, de })`
  and added to `groups` in `i18n/index.ts`. TypeScript rejects a language that misses a key.
- In a component: `const t = useT()` (the component redraws on language change).
  Outside React: `t` imported directly. Variables: `t("cle", { nom })` for `{nom}`.
  Plural: key `x` and `x_one`, with `{ n }`.
- Dates and numbers: `locale()` for `Intl` and `toLocaleString`.
- No hard-coded displayed text in components.
