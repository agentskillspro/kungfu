---
name: hello-python
description: A simple Python skill that greets users. Demonstrates Claude Skills script execution compatibility.
---

# Hello Python Skill

A Claude Skills compatible Python skill that greets users by name.

## Usage

Send a JSON object with a `name` field:

```json
{"name": "Alice"}
```

The skill will respond with a personalized greeting:

```json
{"greeting": "Hello, Alice!", "timestamp": "2024-01-15T10:30:00"}
```

## Implementation

This skill demonstrates:
1. Reading JSON input from stdin/environment
2. Processing data with Python
3. Returning JSON output

## Dependencies

- Python 3.x (standard library only)
