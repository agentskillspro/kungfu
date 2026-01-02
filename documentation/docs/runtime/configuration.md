# Configuration

Complete reference for configuring the OpenSkills runtime.

## Configuration Sources

Configuration is loaded in order of priority:

1. **Command-line flags** (highest priority)
2. **Environment variables**
3. **Configuration file** (`openskills.toml`)
4. **Default values** (lowest priority)

## Command-Line Flags

```bash
openskills serve [OPTIONS]

Options:
  --host <HOST>              Bind address [default: 127.0.0.1]
  --port <PORT>              Port number [default: 8400]
  --skills-dir <PATH>        Skills directory [default: ./skills]

  # TLS
  --tls-cert <PATH>          TLS certificate file
  --tls-key <PATH>           TLS private key file

  # Authentication
  --api-key <KEY>            Require API key for /v1/* endpoints

  # Rate Limiting
  --rate-limit <N>           Requests per minute per IP [default: 0 (disabled)]
  --rate-limit-burst <N>     Burst size [default: rate-limit / 4]

  # Logging
  --log-level <LEVEL>        Log level: error, warn, info, debug, trace
  --audit-file <PATH>        Write audit log to file

  # Metrics
  --metrics                  Enable Prometheus metrics at /metrics

  # Runtime Limits
  --timeout <MS>             Default execution timeout [default: 30000]
  --max-memory <MB>          Default memory limit [default: 128]
```

## Environment Variables

All options can be set via environment variables with `OPENSKILLS_` prefix:

| Variable | Description |
|----------|-------------|
| `OPENSKILLS_HOST` | Bind address |
| `OPENSKILLS_PORT` | Port number |
| `OPENSKILLS_SKILLS_DIR` | Skills directory |
| `OPENSKILLS_TLS_CERT` | TLS certificate path |
| `OPENSKILLS_TLS_KEY` | TLS key path |
| `OPENSKILLS_API_KEY` | API key for authentication |
| `OPENSKILLS_LOG_LEVEL` | Logging level |

Example:

```bash
export OPENSKILLS_PORT=9000
export OPENSKILLS_API_KEY=secret123
openskills serve
```

## Configuration File

Create `openskills.toml` in the current directory or `~/.openskills/config.toml`:

```toml
# Server settings
[server]
host = "127.0.0.1"
port = 8400

# TLS configuration
[tls]
cert = "/path/to/cert.pem"
key = "/path/to/key.pem"

# Authentication
[auth]
api_key = "your-secret-api-key"

# Rate limiting
[rate_limit]
requests_per_minute = 100
burst = 25

# Skills configuration
[skills]
path = "./skills"
watch = true              # Hot reload on changes

# Runtime defaults
[runtime]
timeout_ms = 30000
max_memory_mb = 128
max_fuel = 10000000

# Policy controls
[policy]
allow_all = true          # Allow all skills
# Or specify allowed skills:
# allowed_skills = ["calculator", "echo-test"]
# blocked_skills = ["dangerous-skill"]

# Logging
[logging]
level = "info"            # error, warn, info, debug, trace
format = "pretty"         # pretty, json, compact
audit_file = "/var/log/openskills/audit.log"

# Metrics
[metrics]
enabled = true
path = "/metrics"

# Registry configuration
[[registry]]
name = "openskills-public"
url = "https://raw.githubusercontent.com/openskills/openskills-registry/main"
priority = 100

[[registry]]
name = "my-private"
url = "https://raw.githubusercontent.com/my-org/my-registry/main"
priority = 50
auth = "github"           # Use GITHUB_TOKEN for auth
```

## Configuration Sections

### [server]

HTTP server settings.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `host` | string | `127.0.0.1` | Bind address |
| `port` | integer | `8400` | Port number |

### [tls]

TLS/HTTPS configuration.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `cert` | string | - | Path to certificate file |
| `key` | string | - | Path to private key file |

### [auth]

Authentication settings.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `api_key` | string | - | API key for `/v1/*` endpoints |

When set, all `/v1/*` endpoints require the `X-API-Key` header.

### [rate_limit]

Rate limiting configuration.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `requests_per_minute` | integer | 0 | Limit per IP (0 = disabled) |
| `burst` | integer | rpm/4 | Burst allowance |

### [skills]

Skills discovery settings.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `path` | string | `./skills` | Skills directory |
| `watch` | boolean | `true` | Hot reload on changes |

### [runtime]

Execution defaults.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `timeout_ms` | integer | 30000 | Default timeout |
| `max_memory_mb` | integer | 128 | Default memory limit |
| `max_fuel` | integer | 10000000 | Default CPU limit (WASM) |

### [policy]

Security policy.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `allow_all` | boolean | `true` | Allow all skills |
| `allowed_skills` | string[] | - | Whitelist of skill names |
| `blocked_skills` | string[] | - | Blacklist of skill names |

### [logging]

Logging configuration.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `level` | string | `info` | Log level |
| `format` | string | `pretty` | Output format |
| `audit_file` | string | - | Audit log path |

### [[registry]]

Registry sources (can have multiple).

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `name` | string | - | Registry identifier |
| `url` | string | - | Base URL |
| `priority` | integer | 100 | Higher = preferred |
| `auth` | string | - | Auth method: `github`, `api_key` |

## Example Configurations

### Development

```toml
[server]
host = "127.0.0.1"
port = 8400

[skills]
path = "./skills"
watch = true

[logging]
level = "debug"
format = "pretty"
```

### Production

```toml
[server]
host = "0.0.0.0"
port = 443

[tls]
cert = "/etc/ssl/certs/openskills.pem"
key = "/etc/ssl/private/openskills.key"

[auth]
api_key = "${OPENSKILLS_API_KEY}"

[rate_limit]
requests_per_minute = 100
burst = 25

[skills]
path = "/var/lib/openskills/skills"
watch = false

[runtime]
timeout_ms = 10000
max_memory_mb = 64

[logging]
level = "info"
format = "json"
audit_file = "/var/log/openskills/audit.log"

[metrics]
enabled = true
```
