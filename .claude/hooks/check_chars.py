#!/usr/bin/env python3
"""PostToolUse (Edit, Write, MultiEdit) : refuse les caractères interdits par la règle universelle.

Code de sortie 2 = le message sur stderr est renvoyé à l'agent, qui doit corriger le fichier.
"""
import json
import os
import re
import sys

FORBIDDEN = re.compile("[—–…“”‘’]")
NAMES = {"—": "tiret cadratin", "–": "demi-cadratin", "…": "points de suspension", "“": "guillemet courbe", "”": "guillemet courbe", "‘": "apostrophe courbe", "’": "apostrophe courbe"}
# Ces fichiers citent les caractères interdits pour les décrire.
ALLOWED = {"CLAUDE.md", "SKILL.md", "check_chars.py"}
SKIP_DIRS = ("node_modules", "/target/", "/dist/", "/gen/", ".venv")

data = json.load(sys.stdin)
path = (data.get("tool_input") or {}).get("file_path") or ""
root = os.environ.get("CLAUDE_PROJECT_DIR", "")
if not path or os.path.basename(path) in ALLOWED or any(d in path for d in SKIP_DIRS):
    sys.exit(0)
if root and not os.path.abspath(path).startswith(os.path.abspath(root)):
    sys.exit(0)
try:
    with open(path, encoding="utf-8") as f:
        lines = f.readlines()
except (OSError, UnicodeDecodeError):
    sys.exit(0)

hits = [(i + 1, m.group(), line.strip()) for i, line in enumerate(lines) for m in FORBIDDEN.finditer(line)]
if hits:
    out = [f"{os.path.relpath(path, root or '.')} contient des caractères interdits (règle universelle de CLAUDE.md) :"]
    out += [f"  ligne {n} : {NAMES[c]} dans « {text[:100]} »" for n, c, text in hits[:15]]
    out.append("Remplacer : tiret par « : » « , » ou « · », « ... » pour les points de suspension, guillemets et apostrophes droits.")
    print("\n".join(out), file=sys.stderr)
    sys.exit(2)
