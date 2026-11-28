---
paths:
  - "app/src/**"
  - "app/index.html"
---

# Travail sur l'interface

- Charger le skill `vocailo-ui` avant d'écrire du code ou du texte d'interface.
- Carte des fichiers et composants maison : `docs/frontend.md`. Réutiliser `Select`, `useContextMenu`,
  `title`/`<Info>`, `AudioPlayer`, et les primitives de `components/ui.tsx` avant d'en créer.
- Un nouvel appel au backend se déclare dans `api.ts` (types compris), jamais d'`invoke` direct ailleurs.
- Un nouveau réglage : champ dans `settings.rs` (avec valeur par défaut) et dans `Settings` de `api.ts`.
- Après modification : `npx tsc --noEmit`, puis mettre à jour `docs/frontend.md` si la structure,
  un composant partagé ou une convention change.
