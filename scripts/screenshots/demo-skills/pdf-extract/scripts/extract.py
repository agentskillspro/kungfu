#!/usr/bin/env python3
"""Extract text from a PDF using pdftotext."""
import json, os, subprocess, sys

args = json.loads(os.environ.get("SKILL_INPUT") or sys.stdin.read() or "{}")
path = args.get("path", "document.pdf")
out = subprocess.run(["pdftotext", "-layout", path, "-"], capture_output=True, text=True)
print(json.dumps({"text": out.stdout[:2000], "ok": out.returncode == 0}))
