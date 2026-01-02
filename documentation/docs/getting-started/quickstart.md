# Quick Start

Get OpenSkills running in 5 minutes.

## Start the Runtime

```bash
# Start with default settings
openskills serve

# Or specify a skills directory
openskills serve --skills-dir ./my-skills --port 8400
```

You should see:

```
OpenSkills Runtime v0.1.0
Listening on http://127.0.0.1:8400
Skills loaded: 3
```

## List Available Skills

```bash
curl http://localhost:8400/v1/skills | jq
```

Response:

```json
{
  "skills": [
    {
      "name": "echo-test",
      "description": "Echoes back the input message. Use for testing.",
      "execution_mode": "script"
    },
    {
      "name": "hello-python",
      "description": "A Python hello world skill.",
      "execution_mode": "script"
    }
  ]
}
```

## Execute a Skill

```bash
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{
    "skill_name": "echo-test",
    "arguments": {"message": "Hello, OpenSkills!"}
  }'
```

Response:

```json
{
  "status": "ok",
  "output": {
    "echo": "Hello, OpenSkills!",
    "length": 18
  },
  "metadata": {
    "duration_ms": 12,
    "execution_mode": "script"
  }
}
```

## Run Skills from CLI

You can also run skills directly without the server:

```bash
# Run a skill with JSON input
openskills run echo-test --input '{"message": "Hello from CLI"}'

# Run with input from a file
openskills run my-skill --input-file data.json

# Run with input from stdin
echo '{"message": "piped input"}' | openskills run echo-test
```

## Install Skills from Registry

```bash
# Update your local index
openskills update

# Search for skills
openskills search "calculator"

# Install a skill
openskills install calculator

# Run the installed skill
openskills run calculator --input '{"expression": "2 + 2"}'
```

## View Skill Information

```bash
# Show skill details
openskills info echo-test
```

Output:

```
Skill: echo-test
Description: Echoes back the input message. Use for testing.
Execution Mode: script
Location: /home/user/.openskills/skills/echo-test

Scripts:
  - scripts/main.py

Dependencies:
  Python packages: json, os, sys (stdlib)
```

## Health Check

```bash
curl http://localhost:8400/health
```

Response:

```json
{
  "status": "healthy",
  "version": "0.1.0",
  "skills_loaded": 3,
  "uptime_seconds": 120
}
```

## Production Setup

For production deployments, enable TLS and authentication:

```bash
# Generate self-signed certificate (for testing)
openssl req -x509 -newkey rsa:4096 -keyout key.pem -out cert.pem -days 365 -nodes

# Run with TLS and API key
openskills serve \
  --tls-cert cert.pem \
  --tls-key key.pem \
  --api-key "your-secret-api-key" \
  --rate-limit 100
```

Access with:

```bash
curl -k -H "X-API-Key: your-secret-api-key" https://localhost:8400/v1/skills
```

## What's Next?

- [Write Your First Skill](first-skill.md) - Create a custom skill from scratch
- [Core Concepts](../concepts/index.md) - Understand how skills work
- [CLI Reference](../reference/cli.md) - Full command reference
