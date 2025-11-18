---
name: demo-echo
description: Echoes the JSON arguments passed to it. Use for testing the local skills service.
---

# Demo Echo Skill

Use this skill to verify the local service is wired correctly. Invoke it when you need to inspect the arguments flowing from a model to the sandbox.

## Usage

1. Provide any JSON payload in the tool arguments.
2. The skill writes that payload to stdout and returns it to the model.
3. Inspect `scripts/echo.py` if you want to customize the response shape.
