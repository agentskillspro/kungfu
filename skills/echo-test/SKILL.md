---
name: echo-test
description: Echoes back the input message with its length. Use for testing basic skill execution and validating the runtime.

runtime:
  type: wasm
  module: skill.wasm
  timeout_ms: 5000
  max_memory_mb: 16

capabilities:
  network: none
  http: false
  env_vars: []

input_schema:
  type: object
  properties:
    message:
      type: string
      description: Message to echo back
  required:
    - message

output_schema:
  type: object
  properties:
    echo:
      type: string
      description: The echoed message
    length:
      type: integer
      description: Length of the message
version: "1.0.0"
---

# Echo Test Skill

A simple skill that echoes back the input message along with its length. This skill is used for testing the KungFu runtime and validating that skill execution works correctly.

## Usage

Send a JSON object with a `message` field:

```json
{"message": "hello world"}
```

The skill will respond with:

```json
{"echo": "hello world", "length": 11}
```

## Implementation

This skill demonstrates the basic WASM skill structure:

1. Parse JSON input from the runtime
2. Process the data (extract message, calculate length)
3. Return JSON output to the runtime

## Example

```bash
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{"skill_name": "echo-test", "arguments": {"message": "Hello, KungFu!"}}'
```

Response:
```json
{
  "status": "ok",
  "output": {
    "echo": "Hello, KungFu!",
    "length": 18
  },
  "metadata": {
    "duration_ms": 5,
    "fuel_consumed": 1234
  }
}
```
