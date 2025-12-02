# Security

OpenSkills provides two execution modes with different security profiles. Choose the appropriate mode based on your trust model and deployment environment.

## Execution Mode Security

### Script Mode (Native)

**Trust Level: Full Host Access**

Scripts run directly on the host system with the same permissions as the OpenSkills process. This mode is suitable for:
- Locally developed skills you control
- Development and testing environments
- Skills that require host-specific tools

**Risks:**
- Scripts can access the filesystem
- Scripts can make network requests
- Scripts can execute system commands
- Scripts can read environment variables
- Malicious scripts could exfiltrate data or compromise the system

**Mitigations:**
- Only run skills from trusted sources
- Review script code before execution
- Run OpenSkills with minimal permissions (dedicated user)
- Use container isolation if running untrusted skills

### WASM Mode (Sandboxed)

**Trust Level: Capability-Based Isolation**

WASM skills run in a secure sandbox with explicit capability grants:

```
┌─────────────────────────────────────────────────────────────┐
│                      Host System                             │
│  ┌───────────────────────────────────────────────────────┐  │
│  │                  OpenSkills Runtime                    │  │
│  │  ┌─────────────────────────────────────────────────┐  │  │
│  │  │              WASM Sandbox                        │  │  │
│  │  │                                                  │  │  │
│  │  │  ✗ No filesystem access                         │  │  │
│  │  │  ✗ No arbitrary network                          │  │  │
│  │  │  ✗ No system commands                            │  │  │
│  │  │  ✗ No unrestricted env vars                      │  │  │
│  │  │                                                  │  │  │
│  │  │  ✓ Explicit HTTP (if capability.http)           │  │  │
│  │  │  ✓ Allowed env vars only                         │  │  │
│  │  │  ✓ Memory-limited                                │  │  │
│  │  │  ✓ CPU-metered (fuel)                            │  │  │
│  │  │  ✓ Time-limited                                  │  │  │
│  │  └─────────────────────────────────────────────────┘  │  │
│  └───────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────┘
```

**Capabilities must be explicitly granted:**

```yaml
capabilities:
  network: outbound      # Only if skill needs HTTP
  http: true             # Only if skill needs HTTP host functions
  env_vars:              # Only listed variables accessible
    - API_KEY
```

## Best Practices

### 1. Source Verification

Only use skills from trusted sources:

```bash
# Good: Skills from your organization
openskills serve --skills-dir ./company-skills

# Risky: Skills from unknown sources
openskills serve --skills-dir ./downloaded-skills  # Review first!
```

### 2. Least Privilege

Run OpenSkills with minimal permissions:

```bash
# Create dedicated user
sudo useradd -r -s /bin/false openskills

# Run as dedicated user
sudo -u openskills openskills serve --skills-dir ./skills
```

### 3. API Authentication

Always use API keys in production:

```bash
# Generate secure key
API_KEY=$(openssl rand -hex 32)

# Start with authentication
openskills serve --api-key "$API_KEY"
```

### 4. TLS Encryption

Use HTTPS for all network communication:

```bash
openskills serve \
  --tls-cert /path/to/cert.pem \
  --tls-key /path/to/key.pem
```

### 5. Rate Limiting

Prevent abuse with rate limiting:

```bash
openskills serve \
  --rate-limit 100 \
  --rate-limit-burst 25
```

### 6. Audit Logging

Enable audit logs for compliance and forensics:

```bash
openskills serve --audit-file /var/log/openskills/audit.log
```

Audit log format:
```json
{
  "timestamp": "2024-01-15T10:30:00Z",
  "event": "skill_execution",
  "skill": "data-processor",
  "client_ip": "192.168.1.100",
  "duration_ms": 45,
  "status": "ok"
}
```

### 7. Container Isolation

For untrusted skills, add container isolation:

```dockerfile
FROM rust:slim
RUN useradd -r openskills
USER openskills
COPY openskills /usr/local/bin/
COPY skills/ /skills/
CMD ["openskills", "serve", "--skills-dir", "/skills"]
```

```bash
docker run --read-only \
  --security-opt no-new-privileges \
  --cap-drop ALL \
  -p 8400:8400 \
  openskills-runtime
```

## Threat Model

### Malicious Skills

| Threat | Script Mode | WASM Mode |
|--------|-------------|-----------|
| Data exfiltration | Possible | Blocked (unless http enabled) |
| File system access | Full access | Blocked |
| Command execution | Possible | Blocked |
| Resource exhaustion | Limited by OS | Fuel/memory limited |
| Env var leakage | All accessible | Only allowed vars |

### Network Attacks

| Threat | Mitigation |
|--------|------------|
| Unauthorized access | API key authentication |
| Man-in-the-middle | TLS encryption |
| DDoS | Rate limiting |
| Request smuggling | Input validation |

### Supply Chain

| Threat | Mitigation |
|--------|------------|
| Compromised skills | Source verification, code review |
| Dependency confusion | Explicit dependency listing |
| Version pinning | Skill versioning (name-v2) |

## Security Checklist

### Development
- [ ] Review all skill code before use
- [ ] Use WASM mode for untrusted skills
- [ ] Minimize capability grants
- [ ] Test with minimal permissions

### Production
- [ ] Enable TLS (`--tls-cert`, `--tls-key`)
- [ ] Set API key (`--api-key`)
- [ ] Enable rate limiting (`--rate-limit`)
- [ ] Enable audit logging (`--audit-file`)
- [ ] Run as non-root user
- [ ] Use read-only filesystem where possible
- [ ] Monitor logs for anomalies

### Compliance
- [ ] Document skill sources and versions
- [ ] Maintain audit log retention
- [ ] Regular security reviews
- [ ] Incident response plan

## Reporting Security Issues

If you discover a security vulnerability in OpenSkills Runtime:

1. **Do not** open a public issue
2. Email security details to: [security@openskills.dev]
3. Include reproduction steps and impact assessment
4. Allow 90 days for fix before public disclosure

We follow responsible disclosure practices and will credit reporters.
