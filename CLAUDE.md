# Vocailo

- Avant toute modification d'interface ou tout texte affiché, charger le skill `vocailo-ui` (`.claude/skills/vocailo-ui/SKILL.md`).
- Règle universelle, pour tout le dépôt (UI, Rust, docs, commits) : aucun tiret cadratin ou demi-cadratin (`—`, `–`), aucun caractère `…`, aucun guillemet courbe (`“ ” ‘ ’`). Utiliser `:`, `,`, `·`, `...`, `"`, `'` (les guillemets français `« »` restent autorisés).
- Builds Windows lancées depuis WSL via `cmd.exe /c "cd /d C:\... && ..."`. Ne jamais lancer `npm install` depuis WSL. Build GPU : `npm run dev:gpu`. Release : `npm run release -- x.y.z`.
