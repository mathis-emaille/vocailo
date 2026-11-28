#!/usr/bin/env python3
"""Stop : rappelle de mettre la doc à jour quand du code a changé sans que `docs/` suive.

Regarde les fichiers modifiés non commités et ceux des commits pas encore poussés. Ne bloque
qu'une fois par tâche (`stop_hook_active`) : si aucune doc n'est concernée, l'agent le dit et termine.
"""
import json
import os
import subprocess
import sys

CODE = ("app/src/", "app/src-tauri/src/", "app/src-tauri/tauri.conf.json", "app/src-tauri/Cargo.toml",
        "app/src-tauri/.cargo/", "app/scripts/", "app/index.html", "transcriber/")
DOCS = ("docs/", "CLAUDE.md", "README.md", ".claude/")

data = json.load(sys.stdin)
if data.get("stop_hook_active"):
    sys.exit(0)
root = os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd()


def git(*args: str) -> list[str]:
    try:
        out = subprocess.run(["git", "-C", root, *args], capture_output=True, text=True, timeout=20).stdout
    except (OSError, subprocess.TimeoutExpired):
        return []
    return [l for l in out.splitlines() if l.strip()]


changed = {l[3:].split(" -> ")[-1].strip('"') for l in git("status", "--porcelain")}
changed |= set(git("diff", "--name-only", "@{upstream}...HEAD"))

code = sorted(p for p in changed if p.startswith(CODE))
docs = [p for p in changed if p.startswith(DOCS)]
if code and not docs:
    listed = "\n".join(f"  {p}" for p in code[:12])
    print(
        "Du code a changé mais aucune doc n'a été mise à jour :\n"
        f"{listed}\n"
        "Mettre à jour le fichier docs/ concerné (voir la carte de CLAUDE.md), ou docs/gotchas.md pour un piège.\n"
        "Si le changement n'affecte aucune doc (correctif interne, style), le dire en une phrase et terminer.",
        file=sys.stderr,
    )
    sys.exit(2)
