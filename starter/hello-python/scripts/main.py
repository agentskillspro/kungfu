#!/usr/bin/env python3
"""Greet someone by name. Input comes from SKILL_INPUT or stdin as JSON."""

import json
import os
import sys
from datetime import datetime, timezone


def main():
    raw = os.environ.get("SKILL_INPUT") or sys.stdin.read()
    try:
        data = json.loads(raw) if raw else {}
    except json.JSONDecodeError as e:
        print(json.dumps({"error": f"Invalid JSON input: {e}"}))
        sys.exit(1)

    print(json.dumps({
        "greeting": f"Hello, {data.get('name', 'World')}!",
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "skill": os.environ.get("SKILL_NAME", "hello-python"),
    }))


if __name__ == "__main__":
    main()
