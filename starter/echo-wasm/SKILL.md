---
name: echo-wasm
description: Echo a message back with its length. An example of a sandboxed WASM skill; use it to check that WASM execution works on this server.
---

# Echo (WASM)

Send `{"message": "hello"}` and get `{"echoed": "hello", "length": 5}` back.

This skill is WebAssembly: it runs inside kungfu's sandbox with a CPU budget,
a memory cap and a time limit, and it has no file system or network access.
Source: https://github.com/claudeskillspro/kungfu/tree/main/skills/echo-wasm
