---
name: hello-python
description: Greet someone by name from a Python script. An example of a script skill; use it to check that script execution works on this server.
---

# Hello (Python)

Runs `scripts/main.py`, which reads JSON input such as `{"name": "Ada"}` and
returns `{"greeting": "Hello, Ada!", ...}`.

Script skills run as a host process with a scrubbed environment and a time
limit. They are not sandboxed like WASM skills, so only serve scripts you trust
(`kungfu scan` them first).
