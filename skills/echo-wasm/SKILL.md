---
name: echo-wasm
description: Echo a message back with its length (Rust compiled to WebAssembly). A test fixture for WASM execution.
---

# Echo WASM Skill

A simple echo skill implemented in Rust and compiled to WebAssembly.

## Usage

Send a message and receive it back with metadata.

## Example

Input:
```json
{"message": "Hello, KungFu!"}
```

Output:
```json
{"echoed": "Hello, KungFu!", "length": 18}
```

## Implementation

This skill demonstrates the basic WASM skill interface:
1. Receive JSON input via `execute(ptr, len)`
2. Parse input, process it
3. Return JSON output pointer
