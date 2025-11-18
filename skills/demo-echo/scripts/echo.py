#!/usr/bin/env python3
"""Simple echo script used for service verification."""

import json
import sys

def main() -> None:
    payload = sys.stdin.read().strip()
    if not payload:
        print(json.dumps({"error": "no payload"}))
        return
    try:
        data = json.loads(payload)
    except json.JSONDecodeError:
        print(json.dumps({"raw": payload}))
        return
    print(json.dumps({"received": data}))


if __name__ == "__main__":
    main()
