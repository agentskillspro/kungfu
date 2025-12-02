# Echo WASM Skill

A simple echo skill implemented in Rust and compiled to WebAssembly.

## Usage

Send a message and receive it back with metadata.

## Example

Input:
```json
{"message": "Hello, OpenSkills!"}
```

Output:
```json
{"echoed": "Hello, OpenSkills!", "length": 18}
```

## Implementation

This skill demonstrates the basic WASM skill interface:
1. Receive JSON input via `execute(ptr, len)`
2. Parse input, process it
3. Return JSON output pointer
