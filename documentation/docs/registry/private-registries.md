# Private Registries

Create your own skill registry for internal or organizational use.

## Why Private Registries?

- **Internal skills** - Company-specific skills not for public sharing
- **Controlled distribution** - Approve skills before deployment
- **Air-gapped environments** - No external network access
- **Custom verification** - Your own review process

## Registry Structure

A registry is a Git repository with this structure:

```
my-registry/
├── config/
│   ├── registry.toml      # Registry configuration
│   └── whitelist.toml     # Trusted sources (optional)
├── skills/                # Skill packages
│   ├── my-skill/
│   │   ├── SKILL.md
│   │   └── skill.wasm
│   └── another-skill/
│       ├── SKILL.md
│       └── scripts/
│           └── main.py
├── index/
│   └── index.db           # SQLite skill index
├── .gitattributes         # Git LFS configuration
└── .github/workflows/     # CI/CD automation
```

## Creating a Registry

### Step 1: Fork the Template

```bash
# Fork the public registry as a template
gh repo fork openskills/openskills-registry --clone
cd openskills-registry
```

Or create from scratch:

```bash
mkdir my-registry && cd my-registry
git init
mkdir -p config skills index .github/workflows
```

### Step 2: Configure Git LFS

Large files (WASM modules) use Git LFS:

```bash
git lfs install
git lfs track "*.wasm"
git lfs track "index.db"
```

Create `.gitattributes`:

```
*.wasm filter=lfs diff=lfs merge=lfs -text
index.db filter=lfs diff=lfs merge=lfs -text
```

### Step 3: Registry Configuration

Create `config/registry.toml`:

```toml
[registry]
name = "my-private-registry"
url = "https://raw.githubusercontent.com/my-org/my-registry/main"
description = "Internal skills for My Organization"

[maintainers]
emails = ["admin@example.com"]
```

### Step 4: Add Skills

```bash
# Create skill directory
mkdir -p skills/my-internal-skill

# Add SKILL.md and implementation
# ...
```

### Step 5: Build the Index

```bash
openskills registry build-index \
    --skills-dir ./skills \
    --output ./index/index.db
```

This creates the SQLite index with all skill metadata.

### Step 6: Push to Remote

```bash
git add .
git commit -m "Initial registry setup"
git push origin main
```

## Configuring Clients

### Add Your Registry

```bash
openskills registry add my-private \
    https://raw.githubusercontent.com/my-org/my-registry/main
```

Or in `~/.openskills/config.toml`:

```toml
[[registry]]
name = "my-private"
url = "https://raw.githubusercontent.com/my-org/my-registry/main"
priority = 50
auth = "github"  # For private GitHub repos
```

### Priority

Higher priority registries are checked first:

```toml
[[registry]]
name = "my-private"
priority = 150  # Checked before public (priority 100)

[[registry]]
name = "openskills-public"
priority = 100
```

## Authentication

### GitHub Private Repos

```bash
# Set token
openskills auth github --token ghp_xxxx
# Or: export GITHUB_TOKEN=ghp_xxxx
```

Config:

```toml
[[registry]]
name = "my-private"
url = "https://raw.githubusercontent.com/my-org/private-registry/main"
auth = "github"
```

### API Key

For custom hosting:

```bash
openskills auth api-key --name my-registry --key xxxx
```

Config:

```toml
[[registry]]
name = "my-registry"
url = "https://registry.example.com"
auth = "api_key"
```

### HTTP Basic Auth

```toml
[[registry]]
name = "internal"
url = "https://registry.internal.example.com"
auth = "basic"
username = "registry-user"
password = "${REGISTRY_PASSWORD}"
```

## CI/CD Automation

### GitHub Actions: Rebuild Index

Create `.github/workflows/rebuild-index.yml`:

```yaml
name: Rebuild Index

on:
  push:
    branches: [main]
    paths:
      - 'skills/**'

jobs:
  rebuild:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          lfs: true

      - name: Install OpenSkills CLI
        run: |
          curl -sSL https://openskills.dev/install.sh | bash

      - name: Rebuild index
        run: |
          openskills registry build-index \
            --skills-dir ./skills \
            --output ./index/index.db

      - name: Commit updated index
        run: |
          git config user.name "GitHub Actions"
          git config user.email "actions@github.com"
          git add index/index.db
          git commit -m "Rebuild index" || exit 0
          git push
```

### Validate PRs

Create `.github/workflows/validate-pr.yml`:

```yaml
name: Validate PR

on:
  pull_request:
    paths:
      - 'skills/**'

jobs:
  validate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install OpenSkills CLI
        run: curl -sSL https://openskills.dev/install.sh | bash

      - name: Validate skills
        run: |
          for skill in skills/*/; do
            openskills validate "$skill"
          done
```

## Syncing from Upstream

### Whitelist Configuration

Create `config/whitelist.toml` to sync from trusted sources:

```toml
[[source]]
name = "team-skills"
url = "https://github.com/my-team/skills-repo"
branch = "main"
path = "skills/"
auto_sync = true

[[source]]
name = "vendor-skills"
url = "https://github.com/vendor/approved-skills"
branch = "v2"
skills = ["skill-a", "skill-b"]  # Only sync specific skills
```

### Sync Command

```bash
openskills registry sync \
    --whitelist ./config/whitelist.toml \
    --skills-dir ./skills
```

### Automated Sync

```yaml
name: Sync Whitelisted

on:
  schedule:
    - cron: '0 */6 * * *'  # Every 6 hours

jobs:
  sync:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          lfs: true

      - name: Sync from whitelist
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          openskills registry sync \
            --whitelist ./config/whitelist.toml \
            --skills-dir ./skills

      - name: Rebuild index
        run: |
          openskills registry build-index \
            --skills-dir ./skills \
            --output ./index/index.db

      - name: Commit changes
        run: |
          git add .
          git commit -m "Sync whitelisted skills" || exit 0
          git push
```

## Verification in Private Registries

### Mark Skills Verified

```bash
openskills registry verify my-skill --skills-dir ./skills
```

### Mark Unverified

```bash
openskills registry verify my-skill --unverify --skills-dir ./skills
```

### Verification Metadata

Skills get a `_verified` field in the index:

```sql
SELECT name, verified, verified_at, verified_by FROM skills;
```

## Self-Hosted Registry Server

For high-availability, you can run a registry server:

```bash
openskills registry serve \
    --skills-dir ./skills \
    --port 8500 \
    --tls-cert cert.pem \
    --tls-key key.pem
```

This provides a REST API for registry operations instead of raw GitHub access.

### Client Configuration

```toml
[[registry]]
name = "internal-server"
url = "https://registry.internal:8500"
type = "server"  # Instead of "github"
```
