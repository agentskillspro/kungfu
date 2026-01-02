# CLI Reference

Complete reference for the `openskills` command-line interface.

## Global Options

```bash
openskills [OPTIONS] <COMMAND>

Options:
  -v, --verbose          Increase output verbosity
  -q, --quiet            Suppress non-essential output
  --config <PATH>        Path to config file
  --log-level <LEVEL>    Log level: error, warn, info, debug, trace
  -h, --help             Print help
  -V, --version          Print version
```

## Commands

### serve

Start the HTTP server.

```bash
openskills serve [OPTIONS]

Options:
  --host <HOST>              Bind address [default: 127.0.0.1]
  --port <PORT>              Port number [default: 8400]
  --skills-dir <PATH>        Skills directory [default: ./skills]

  --tls-cert <PATH>          TLS certificate file
  --tls-key <PATH>           TLS private key file

  --api-key <KEY>            Require API key for /v1/* endpoints

  --rate-limit <N>           Requests per minute per IP
  --rate-limit-burst <N>     Burst size

  --timeout <MS>             Default execution timeout [default: 30000]
  --max-memory <MB>          Default memory limit [default: 128]

  --audit-file <PATH>        Write audit log to file
  --metrics                  Enable Prometheus metrics at /metrics
```

**Examples:**

```bash
# Basic server
openskills serve

# Production setup
openskills serve \
  --host 0.0.0.0 \
  --port 443 \
  --tls-cert cert.pem \
  --tls-key key.pem \
  --api-key "$API_KEY" \
  --rate-limit 100 \
  --audit-file /var/log/openskills/audit.log
```

### run

Execute a skill directly without starting a server.

```bash
openskills run <SKILL> [OPTIONS]

Arguments:
  <SKILL>                    Skill name or path

Options:
  --input <JSON>             JSON input as string
  --input-file <PATH>        Read input from file
  --skills-dir <PATH>        Skills directory
  --timeout <MS>             Execution timeout
  --output <FORMAT>          Output format: json, pretty, raw
```

**Examples:**

```bash
# Run with inline JSON
openskills run calculator --input '{"expression": "2 + 2"}'

# Run with input file
openskills run pdf-processor --input-file request.json

# Pipe input
echo '{"text": "hello"}' | openskills run text-analyzer

# Pretty output
openskills run my-skill --input '{}' --output pretty
```

### validate

Validate a skill package.

```bash
openskills validate <PATH>

Arguments:
  <PATH>                     Path to skill directory
```

**Examples:**

```bash
# Validate single skill
openskills validate ./my-skill

# Validate all skills in directory
for skill in skills/*/; do
  openskills validate "$skill"
done
```

**Output:**

```
Validating: my-skill
✓ SKILL.md found
✓ Valid YAML frontmatter
✓ Required fields present (name, description)
✓ Name format valid
✓ Script entry point found
✓ Python syntax valid

Skill is valid!
```

### info

Show skill information.

```bash
openskills info <SKILL> [OPTIONS]

Arguments:
  <SKILL>                    Skill name

Options:
  --skills-dir <PATH>        Skills directory
  --content                  Show SKILL.md content
  --raw                      Show raw SKILL.md
```

**Examples:**

```bash
# Basic info
openskills info calculator

# Show documentation
openskills info calculator --content
```

### doctor

Check system health.

```bash
openskills doctor
```

**Output:**

```
OpenSkills Runtime v0.1.0
─────────────────────────
✓ Runtime binary found
✓ Skills directory configured
✓ Python 3.x available
✓ jq available (for Bash skills)
✓ Configuration valid

All checks passed!
```

## Registry Commands

### update

Update local index from registries.

```bash
openskills update [OPTIONS]

Options:
  --registry <NAME>          Update specific registry only
```

### search

Search for skills.

```bash
openskills search <QUERY> [OPTIONS]

Arguments:
  <QUERY>                    Search query

Options:
  --verified                 Only verified skills
  --registry <NAME>          Search specific registry
  --verbose                  Show more details
```

**Examples:**

```bash
openskills search "pdf processing"
openskills search calculator --verified
openskills search "internal" --registry my-private
```

### install

Install a skill from registry.

```bash
openskills install <SKILL> [OPTIONS]

Arguments:
  <SKILL>                    Skill name (optionally with @version)

Options:
  --registry <NAME>          Install from specific registry
  --skills-dir <PATH>        Install to directory
  --force                    Force reinstall
```

**Examples:**

```bash
openskills install calculator
openskills install calculator@1.2.0
openskills install internal-skill --registry my-private
```

### list

List installed skills.

```bash
openskills list [OPTIONS]

Options:
  --local                    Show local skills only
  --registry                 Show registry skills only
  --verbose                  Show more details
```

### uninstall

Remove an installed skill.

```bash
openskills uninstall <SKILL> [OPTIONS]

Arguments:
  <SKILL>                    Skill name

Options:
  --yes                      Skip confirmation
```

### upgrade

Update installed skills.

```bash
openskills upgrade [SKILL] [OPTIONS]

Arguments:
  [SKILL]                    Specific skill to upgrade (or all)

Options:
  --check                    Check for updates without installing
```

## Registry Management

### registry list

List configured registries.

```bash
openskills registry list
```

### registry add

Add a new registry.

```bash
openskills registry add <NAME> <URL> [OPTIONS]

Arguments:
  <NAME>                     Registry identifier
  <URL>                      Registry base URL

Options:
  --priority <N>             Priority (higher = preferred)
  --auth <TYPE>              Auth type: github, api_key, basic
```

### registry remove

Remove a registry.

```bash
openskills registry remove <NAME>

Arguments:
  <NAME>                     Registry identifier
```

### registry status

Show registry sync status.

```bash
openskills registry status
```

### registry build-index

Build index from skills directory (for maintainers).

```bash
openskills registry build-index [OPTIONS]

Options:
  --skills-dir <PATH>        Skills directory [default: ./skills]
  --output <PATH>            Output path [default: ./index/index.db]
```

### registry verify

Mark skill verification status (for maintainers).

```bash
openskills registry verify <SKILL> [OPTIONS]

Arguments:
  <SKILL>                    Skill name

Options:
  --skills-dir <PATH>        Skills directory
  --unverify                 Mark as unverified
```

### registry sync

Sync from whitelisted sources (for maintainers).

```bash
openskills registry sync [OPTIONS]

Options:
  --whitelist <PATH>         Whitelist config file
  --skills-dir <PATH>        Target skills directory
```

## Authentication

### auth github

Configure GitHub authentication.

```bash
openskills auth github --token <TOKEN>
```

### auth api-key

Configure API key for a registry.

```bash
openskills auth api-key --name <REGISTRY> --key <KEY>
```

### auth status

Show authentication status.

```bash
openskills auth status
```

## Cache Management

### cache status

Show cache information.

```bash
openskills cache status
```

### cache clear

Clear cached data.

```bash
openskills cache clear [OPTIONS]

Options:
  --index                    Clear index only
  --packages                 Clear packages only
```

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Invalid arguments |
| 3 | Skill not found |
| 4 | Validation failed |
| 5 | Execution failed |
| 6 | Network error |
| 7 | Authentication error |
