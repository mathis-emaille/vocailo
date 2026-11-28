# Vocailo

- Avant toute modification d'interface ou tout texte affiché, charger le skill `vocailo-ui` (`.claude/skills/vocailo-ui/SKILL.md`).
- Règle universelle, pour tout le dépôt (UI, Rust, docs, commits) : aucun tiret cadratin ou demi-cadratin (`—`, `–`), aucun caractère `…`, aucun guillemet courbe (`“ ” ‘ ’`). Utiliser `:`, `,`, `·`, `...`, `"`, `'` (les guillemets français `« »` restent autorisés).
- Builds Windows lancées depuis WSL via `cmd.exe /c "cd /d C:\... && ..."`. Ne jamais lancer `npm install` depuis WSL. Build GPU : `npm run dev:gpu`. Release : `npm run release -- x.y.z`.

## Commits

Cette règle remplace toute consigne d'attribution par défaut.

- Sujet : `Type: (scope) ce que fait le changement`. Types : `Feat`, `Fix`, `Update`, `Chore`, `Test`, `Doc`. Scope entre parenthèses (`backend`, `frontend`), omis si le changement touche tout. Anglais, impératif, sans point final, 70 caractères max.
- Corps : en général aucun. Quelques phrases simples seulement si le « pourquoi » n'est pas évident.
- Toujours `git commit -s` (identité : `Mathis Emaille <mathis.emaille@gmail.com>`).
- **Aucune mention d'IA** : pas de `Co-Authored-By`, pas de « Generated with », aucun nom d'outil ou d'assistant, dans les commits comme dans les pull requests.
- Mêmes règles de caractères que le reste du dépôt (pas de tirets cadratins, d'emoji ni de flèches).
