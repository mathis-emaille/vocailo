#!/usr/bin/env python3
import json
import re
import sys

BAD = re.compile("[—–…“”‘’]")
SKIP = ("CLAUDE.md", "SKILL.md", "check_chars.py")

inp = json.load(sys.stdin).get("tool_input") or {}
path = inp.get("file_path") or ""
if not path or path.endswith(SKIP):
    sys.exit(0)

texts = [inp.get("content") or "", inp.get("new_string") or ""]
texts += [e.get("new_string") or "" for e in inp.get("edits") or []]
hits = [line.strip() for t in texts for line in t.splitlines() if BAD.search(line)]
if hits:
    print("Forbidden characters (em/en dash, ellipsis, curly quotes):", file=sys.stderr)
    for line in hits[:10]:
        print("  " + line[:100], file=sys.stderr)
    sys.exit(2)
