#!/usr/bin/env python3
"""
Hello Python Skill - Claude Skills compatible Python script.

Reads input from:
1. SKILL_INPUT environment variable (JSON string)
2. stdin (JSON string)

Outputs JSON to stdout.
"""

import json
import os
import sys
from datetime import datetime


def main():
    # Read input from environment variable or stdin
    input_json = os.environ.get('SKILL_INPUT')

    if not input_json:
        input_json = sys.stdin.read()

    try:
        data = json.loads(input_json) if input_json else {}
    except json.JSONDecodeError as e:
        print(json.dumps({"error": f"Invalid JSON input: {e}"}))
        sys.exit(1)

    # Get name from input
    name = data.get('name', 'World')

    # Generate response
    response = {
        "greeting": f"Hello, {name}!",
        "timestamp": datetime.utcnow().isoformat(),
        "skill": os.environ.get('SKILL_NAME', 'hello-python'),
    }

    # Output JSON
    print(json.dumps(response))


if __name__ == '__main__':
    main()
