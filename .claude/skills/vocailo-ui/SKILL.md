---
name: vocailo-ui
description: Règles d'écriture et d'UI/UX de Vocailo. À charger avant toute modification d'interface (React, textes affichés, infobulles, menus, listes déroulantes) et avant d'écrire du texte dans ce dépôt (UI, messages Rust, docs, commits).
---

# Règles UI/UX et rédaction de Vocailo

## 1. Aucun caractère « typé IA » (règle universelle)

S'applique à tout le dépôt : textes d'interface, messages d'erreur Rust, commentaires, docs, messages de commit.

| Interdit | Remplacer par |
|---|---|
| `—` tiret cadratin, `–` demi-cadratin | `:` ou `,` ou `·` (séparateur visuel), ou reformuler |
| `…` caractère unique | `...` (trois points) |
| `“ ” ‘ ’` guillemets courbes | `"` et `'` droits (en français, les guillemets `« »` sont autorisés) |

Vérification avant de terminer :

```bash
grep -rnP "—|–|…|[“”‘’]" . --exclude-dir={node_modules,target,.venv,gen,.git,dist} --exclude={SKILL.md,CLAUDE.md}
```

Le résultat doit être vide (ce skill et `CLAUDE.md` sont exclus : ils citent les caractères interdits).

## 2. Une interface se comprend par sa disposition, pas par ses phrases

Règle d'or : **pas de phrase inutile à l'écran.** L'ergonomie (placement, icônes, états, couleurs, animations) doit suffire. Une explication, si elle est utile, va dans une **infobulle**.

- **Libellés courts** : un nom ou deux à trois mots (« Micro », « Applications », « Tout le son du PC »). Pas de sous-titre descriptif sous un titre.
- **Explications** : icône ⓘ via `<Info>` (`app/src/components/Tooltip.tsx`), ou attribut `title` sur l'élément. Tout `title` est rendu en infobulle au thème par `TooltipProvider` : ne jamais compter sur la bulle native.
- **Champs** : `<Field hint="...">` affiche l'aide en ⓘ à côté du libellé, jamais sous le champ.
- **Boutons** : verbe court (« Transcrire », « Mettre à jour »). Les détails (taille de téléchargement, raccourci, conséquence) vont dans le `title` ou une petite pastille (`+547 Mo`).
- **Bouton désactivé** : le `title` va sur un élément parent (un bouton `disabled` ne reçoit pas le survol), et dit ce qu'il manque.
- **États vides** : 2 à 3 mots (« Aucune application audio »), avec le détail au survol.
- **Statuts** : badges (`REC`, `CPU uniquement`, `transcrit`) plutôt que des phrases.
- **Restent en texte visible** : les erreurs, les confirmations destructives (`confirm()`) et le retour d'une action (toasts, « Modifications non enregistrées »). Elles restent courtes.

## 3. Composants maison, jamais ceux du navigateur

- **Listes déroulantes** : `<Select>` (`components/Select.tsx`), jamais `<select>` natif. Libellé principal court, détail dans `hint` (deuxième ligne grise).
- **Clic droit** : le menu du navigateur est neutralisé partout par `ContextMenuProvider`. Tout élément listé ou manipulable (session, tuile d'application...) doit proposer ses actions via `useContextMenu()` : `onContextMenu={(e) => menu(e, [...])}`. Mettre une action destructive en dernier, `danger: true`, après un `"separator"`.
- **Infobulles** : `title` ou `<Info>`, rendues par `TooltipProvider`.
- **Confirmations** : `await confirm({ title, message, confirm: "Supprimer", danger: true })` (`components/Confirm.tsx`), jamais `ask()` du plugin dialog (boîte Windows et son d'alerte). Titre en question courte, conséquence dans `message`, verbe sur le bouton.
- **Raccourcis** : les indiquer dans le menu (`shortcut`) et les gérer au clavier (F2 renommer, Suppr, Entrée démarrer, Échap fermer).

## 4. Mouvement et réactivité

- Animations avec `motion/react` : apparitions en ressort (`type: "spring"`), listes avec `layout` et `AnimatePresence`, indicateurs partagés avec `layoutId`.
- L'interface **change d'état visiblement** selon le contexte (ex. enregistrement : fond rouge qui respire, bouton qui se transforme en stop, formes d'onde en direct).
- Durées courtes (150 à 350 ms), easing `[0.22, 1, 0.36, 1]`. `prefers-reduced-motion` est respecté dans `styles.css` : ne pas le contourner.

## 5. Thème

- Couleurs via les tokens de `styles.css` (`bg`, `panel`, `panel-2`, `line`, `muted`, `accent`, `accent-2`). Pas de blanc ni de gris natifs.
- Panneaux flottants (menus, listes, bulles) : `bg-panel/95`, `backdrop-blur`, `border-line`, `rounded-xl`, ombre portée. Rendus dans un portail pour ne pas être coupés.
