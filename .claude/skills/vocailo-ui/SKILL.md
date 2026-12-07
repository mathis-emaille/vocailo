---
name: vocailo-ui
description: UI/UX and writing rules for Vocailo. Load before any UI change (React, displayed text, tooltips, menus, dropdowns) and before writing text in this repo (UI, Rust messages, docs, commits).
---

# UI/UX and writing rules

## 1. Forbidden characters

Applies to the whole repo: UI text, Rust error messages, comments, docs, commit messages.

| Forbidden | Use |
|---|---|
| `—` em dash, `–` en dash | `:` or `,` or `·`, or rephrase |
| `…` single character | `...` |
| `“ ” ‘ ’` curly quotes | straight `"` and `'` (`« »` allowed in French) |

Check before finishing:

```bash
grep -rnP "—|–|…|[“”‘’]" . --exclude-dir={node_modules,target,.venv,gen,.git,dist} --exclude={SKILL.md,CLAUDE.md}
```

## 2. Layout explains, not sentences

No useless sentence on screen. Placement, icons, states, colors and motion should be enough. A useful explanation goes in a tooltip.

- Short labels: one noun or two to three words. No descriptive subtitle under a title.
- Explanations: `<Info>` icon (`app/src/components/Tooltip.tsx`) or a `title` attribute. Every `title` is rendered as a themed tooltip by `TooltipProvider`.
- Fields: `<Field hint="...">` shows help as an icon next to the label, never under the field.
- Buttons: short verb. Details (download size, shortcut, consequence) go in `title` or a small badge (`+547 MB`).
- Disabled button: put `title` on a parent (a `disabled` button gets no hover) and say what is missing.
- Empty states: 2 to 3 words, details on hover.
- Status: badges (`REC`, `CPU only`, `transcribed`) rather than sentences.
- Visible text stays only for errors, destructive confirmations and action feedback (toasts, unsaved changes). Keep it short.

## 3. Own components, never the browser's

- Dropdowns: `<Select>` (`components/Select.tsx`), never a native `<select>`. Short main label, detail in `hint`.
- Right click: the browser menu is disabled by `ContextMenuProvider`. Every listed or editable item offers its actions through `useContextMenu()`: `onContextMenu={(e) => menu(e, [...])}`. Destructive action last, `danger: true`, after a `"separator"`.
- Tooltips: `title` or `<Info>`, rendered by `TooltipProvider`.
- Confirmations: `await confirm({ title, message, confirm: "Delete", danger: true })` (`components/Confirm.tsx`), never `ask()` from the dialog plugin. Short question as title, consequence in `message`, verb on the button.
- Shortcuts: show them in the menu (`shortcut`) and handle them on the keyboard (F2 rename, Delete, Enter start, Esc close).

## 4. Motion

- Animations with `motion/react`: spring entrances, lists with `layout` and `AnimatePresence`, shared indicators with `layoutId`.
- The UI visibly changes state with context (recording: breathing red background, button turns into stop, live waveforms).
- Short durations (150 to 350 ms), easing `[0.22, 1, 0.36, 1]`. `prefers-reduced-motion` is handled in `styles.css`: do not bypass it.

## 5. Theme

- Colors through the tokens in `styles.css` (`bg`, `panel`, `panel-2`, `line`, `muted`, `accent`, `accent-2`). No native white or gray.
- Floating panels (menus, lists, tooltips): `bg-panel/95`, `backdrop-blur`, `border-line`, `rounded-xl`, drop shadow. Rendered in a portal so they are not clipped.
