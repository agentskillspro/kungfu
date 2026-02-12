# Security

KungFu provides multiple layers of security for skill execution.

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
kungfu serve --tls-cert cert.pem --tls-key key.pem
```

Configuration:

```toml
[tls]
cert = "/etc/ssl/certs/kungfu.pem"
key = "/etc/ssl/private/kungfu.key"
```

## Authentication

### API Key Authentication

Protect endpoints with an API key:

```bash
kungfu serve --api-key "your-secret-key"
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
# api_key = "${KUNGFU_API_KEY}"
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
kungfu serve --rate-limit 100 --rate-limit-burst 25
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
sudo useradd -r -s /bin/false kungfu

# Create skills directory
sudo mkdir /var/lib/kungfu
sudo chown kungfu:kungfu /var/lib/kungfu

# Run as restricted user
sudo -u kungfu kungfu serve \
    --skills-dir /var/lib/kungfu/skills
```

## Audit Logging

Track all skill executions:

```bash
kungfu serve --audit-file /var/log/kungfu/audit.log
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

## Security Scanner

KungFu includes a built-in security scanner that analyzes skills for potential threats before and after installation.

### What It Scans

The scanner checks for:

| Category | Description |
|----------|-------------|
| `DangerousPattern` | Shell injection, eval usage, dangerous system calls |
| `HiddenCharacter` | Zero-width chars, homoglyph attacks, right-to-left overrides |
| `Obfuscation` | Base64-encoded payloads, hex-encoded strings |
| `Url` | External URLs with reputation checking |
| `FileAccess` | Reads/writes to sensitive paths |
| `NetworkAccess` | Outbound connections, socket usage |
| `Dependency` | Unvetted or known-malicious dependencies |
| `PromptInjection` | Attempts to manipulate LLM behavior |

### Running Scans

=== "CLI"

    ```bash
    # Scan a single skill
    kungfu scan my-skill

    # Scan all installed skills
    kungfu scan --all
    ```

=== "Web UI"

    Navigate to Security > Overview and click "Scan" per skill or "Scan All Skills".

=== "API"

    ```bash
    # Scan a single skill
    curl -X POST http://localhost:8400/v1/security/scan \
      -H "Content-Type: application/json" \
      -d '{"skill_name": "my-skill"}'

    # Scan all skills
    curl -X POST http://localhost:8400/v1/security/scan-all
    ```

### Scan Results

Each scan produces a result with:

- **overall_status**: `CLEAN`, `WARNING`, `CRITICAL`, or `ERROR`
- **issues**: List of findings with severity, category, file, line, and recommendation
- **urls_found**: URLs discovered in source with reputation assessment
- **patterns_found**: Matched dangerous patterns with context

### Persistence

Scan results are stored in SQLite at `~/.kungfu/scans.db`. This provides:

- Historical scan data across server restarts
- Per-skill scan history timeline
- Aggregate security summary statistics

### Scan-on-Install

When installing packages via the Web UI or API, you can enable automatic scanning:

```json
{
  "name": "new-skill",
  "scan_after_install": true
}
```

The scan runs immediately after installation and the result is included in the install response.

---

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
