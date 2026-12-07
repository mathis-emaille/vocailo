---
paths:
  - "app/src/**"
  - "app/index.html"
---

# UI

- Load the `vocailo-ui` skill before writing UI code or text.
- File and component map: `docs/frontend.md`. Reuse `Select`, `useContextMenu`, `title`/`<Info>`, `AudioPlayer` and the primitives in `components/ui.tsx` before creating new ones.
- A new backend call is declared in `api.ts` (with types), never a direct `invoke` elsewhere.
- A new setting: field in `settings.rs` (with default) and in `Settings` in `api.ts`.
- After: `npx tsc --noEmit`, then update `docs/frontend.md` if the structure, a shared component or a convention changes.
