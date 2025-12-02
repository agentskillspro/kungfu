from __future__ import annotations

import json
from pathlib import Path
from typing import Dict, Tuple


def parse_frontmatter(md_path: Path) -> Tuple[Dict[str, str], str]:
    """Parse YAML-like frontmatter from a SKILL.md file.

    We keep the parser intentionally small: key-value pairs under the first
    `---` fence. Everything after the closing fence is returned as the body.
    """

    text = md_path.read_text(encoding="utf-8")
    if not text.startswith("---"):
        return {}, text

    lines = text.splitlines()
    metadata: Dict[str, str] = {}
    idx = 1
    while idx < len(lines):
        line = lines[idx].strip()
        if line == "---":
            idx += 1
            break
        if not line or line.startswith("#"):
            idx += 1
            continue
        if ":" in line:
            key, value = line.split(":", 1)
            metadata[key.strip()] = value.strip()
        idx += 1

    body = "\n".join(lines[idx:]) + ("\n" if text.endswith("\n") else "")
    return metadata, body


def ensure_within(root: Path, target: Path) -> Path:
    """Ensure `target` stays under `root` to avoid path traversal."""

    root = root.resolve()
    target = target.resolve()
    try:
        target.relative_to(root)
    except ValueError as exc:
        raise ValueError("Path escapes skill root") from exc
    return target


def load_json(path: Path) -> Dict:
    if not path.exists():
        return {}
    return json.loads(path.read_text(encoding="utf-8"))
