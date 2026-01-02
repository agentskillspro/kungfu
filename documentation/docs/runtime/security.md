# Security

OpenSkills provides multiple layers of security for skill execution.

## Security Model

```
┌─────────────────────────────────────────────────────────────────┐
│                        Application Layer                        │
├─────────────────────────────────────────────────────────────────┤
│  TLS Encryption  │  API Key Auth  │  Rate Limiting  │  Audit   │
├─────────────────────────────────────────────────────────────────┤
│                          Policy Layer                           │
│         Skill Whitelist/Blacklist  │  Capability Checks         │
├─────────────────────────────────────────────────────────────────┤
│                        Execution Layer                          │
│   ┌─────────────────┐              ┌─────────────────────────┐ │
│   │  Script Mode    │              │       WASM Mode         │ │
│   │  (Host Access)  │              │  (Sandboxed Execution)  │ │
│   │                 │              │  - Memory isolation     │ │
│   │  ⚠️ Trusted     │              │  - Capability-based     │ │
│   │    Skills Only  │              │  - Resource limits      │ │
│   └─────────────────┘              └─────────────────────────┘ │
└─────────────────────────────────────────────────────────────────┘
```

## Transport Security (TLS)

Enable HTTPS for encrypted communication:

```bash
# Generate self-signed certificate (development)
openssl req -x509 -newkey rsa:4096 \
    -keyout key.pem -out cert.pem \
    -days 365 -nodes \
    -subj "/CN=localhost"

# Start with TLS
openskills serve --tls-cert cert.pem --tls-key key.pem
```

Configuration:

```toml
[tls]
cert = "/etc/ssl/certs/openskills.pem"
key = "/etc/ssl/private/openskills.key"
```

## Authentication

### API Key Authentication

Protect endpoints with an API key:

```bash
openskills serve --api-key "your-secret-key"
```

Clients must include the key:

```bash
curl -H "X-API-Key: your-secret-key" https://localhost:8400/v1/skills
```

Configuration:

```toml
[auth]
api_key = "your-secret-key"
# Or use environment variable:
# api_key = "${OPENSKILLS_API_KEY}"
```

### Protected Endpoints

With authentication enabled:

| Endpoint | Auth Required |
|----------|---------------|
| `/v1/skills` | Yes |
| `/v1/skills/execute` | Yes |
| `/v1/skills/content` | Yes |
| `/health` | No |
| `/metrics` | No |

## Rate Limiting

Prevent abuse with rate limiting:

```bash
openskills serve --rate-limit 100 --rate-limit-burst 25
```

Configuration:

```toml
[rate_limit]
requests_per_minute = 100
burst = 25
```

Rate limits are per-IP. Exceeded requests receive `429 Too Many Requests`.

## Policy Controls

### Skill Whitelist

Only allow specific skills:

```toml
[policy]
allow_all = false
allowed_skills = [
    "calculator",
    "echo-test",
    "company-api"
]
```

### Skill Blacklist

Block specific skills:

```toml
[policy]
allow_all = true
blocked_skills = [
    "dangerous-skill",
    "untested-skill"
]
```

## WASM Sandboxing

WASM skills run in a secure sandbox:

### Memory Isolation

Each WASM module has its own linear memory:

```yaml
runtime:
  max_memory_mb: 128    # Cannot exceed this limit
```

Modules cannot:

- Access host memory
- Read other modules' memory
- Allocate beyond the limit

### Capability-Based Permissions

Skills must declare required capabilities:

```yaml
capabilities:
  network: none          # No network by default
  http: false           # No HTTP by default
  env_vars: []          # No env vars by default
```

The runtime enforces these declarations:

| Requested | Declared | Result |
|-----------|----------|--------|
| `http_get()` | `http: false` | Error: capability denied |
| `http_get()` | `http: true` | Allowed |
| `env_get("SECRET")` | `env_vars: []` | Error: not in allowlist |
| `env_get("API_KEY")` | `env_vars: [API_KEY]` | Allowed |

### Resource Limits

```yaml
runtime:
  timeout_ms: 30000      # Killed after 30 seconds
  max_fuel: 10000000     # CPU instruction limit
```

## Script Mode Security

!!! warning "Script Mode is Not Sandboxed"
    Script mode runs with the same privileges as the runtime process.

### Best Practices

1. **Only run trusted scripts**
   - Your own skills
   - Verified registry skills
   - Audited third-party skills

2. **Use least privilege**
   - Run runtime as unprivileged user
   - Limit filesystem access
   - Use network namespaces if available

3. **Validate inputs**
   - Check all user input before use
   - Avoid shell injection

4. **Monitor execution**
   - Enable audit logging
   - Watch for anomalies

### Example: Restricted User

```bash
# Create restricted user
sudo useradd -r -s /bin/false openskills

# Create skills directory
sudo mkdir /var/lib/openskills
sudo chown openskills:openskills /var/lib/openskills

# Run as restricted user
sudo -u openskills openskills serve \
    --skills-dir /var/lib/openskills/skills
```

## Audit Logging

Track all skill executions:

```bash
openskills serve --audit-file /var/log/openskills/audit.log
```

Log format (JSON):

```json
{
  "timestamp": "2024-01-15T10:30:00Z",
  "event": "skill_executed",
  "skill_name": "calculator",
  "execution_mode": "wasm",
  "client_ip": "192.168.1.100",
  "duration_ms": 15,
  "status": "success",
  "input_hash": "sha256:abc123...",
  "output_hash": "sha256:def456..."
}
```

Input and output are hashed (not logged in full) for privacy.

## Input Validation

Skills can define JSON Schema for validation:

```yaml
input_schema:
  type: object
  properties:
    expression:
      type: string
      maxLength: 1000
      pattern: "^[0-9+\\-*/().\\s]+$"
  required:
    - expression
  additionalProperties: false
```

The runtime rejects invalid input before execution.

## Security Checklist

### Production Deployment

- [ ] Enable TLS (`--tls-cert`, `--tls-key`)
- [ ] Set API key (`--api-key`)
- [ ] Enable rate limiting (`--rate-limit`)
- [ ] Configure audit logging (`--audit-file`)
- [ ] Use WASM mode for untrusted skills
- [ ] Review skill capabilities before deployment
- [ ] Run as unprivileged user
- [ ] Set resource limits

### Skill Development

- [ ] Declare minimum necessary capabilities
- [ ] Validate all inputs
- [ ] Handle errors gracefully (no stack traces)
- [ ] Don't log sensitive data
- [ ] Test with malformed input
- [ ] Review for injection vulnerabilities
