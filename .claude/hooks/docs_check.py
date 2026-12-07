#!/usr/bin/env python3
import json
import os
import subprocess
import sys

CODE = ("app/src/", "app/src-tauri/src/", "app/src-tauri/tauri.conf.json", "app/src-tauri/Cargo.toml",
        "app/src-tauri/.cargo/", "app/scripts/", "app/index.html", "transcriber/")
DOCS = ("docs/", "CLAUDE.md", "README", ".claude/")

if json.load(sys.stdin).get("stop_hook_active"):
    sys.exit(0)
root = os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd()


def git(*args):
    try:
        out = subprocess.run(["git", "-C", root, *args], capture_output=True, text=True, timeout=20).stdout
    except (OSError, subprocess.TimeoutExpired):
        return []
    return [l for l in out.splitlines() if l.strip()]


changed = {l[3:].split(" -> ")[-1].strip('"') for l in git("status", "--porcelain")}
changed |= set(git("diff", "--name-only", "@{upstream}...HEAD"))
code = sorted(p for p in changed if p.startswith(CODE))
if code and not any(p.startswith(DOCS) for p in changed):
    print("Code changed without a docs/ update:", *code[:10], sep="\n  ", file=sys.stderr)
    print("Update the matching doc (see the map in CLAUDE.md), or say in one sentence that none applies.", file=sys.stderr)
    sys.exit(2)
