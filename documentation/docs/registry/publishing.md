# Publishing Skills

Share your skills with the community by publishing to the OpenSkills Registry.

## Before You Publish

### Requirements

Your skill must have:

1. **SKILL.md** - Valid manifest with YAML frontmatter
2. **Unique name** - Not already in the registry
3. **Clear description** - Explains what and when to use
4. **Working implementation** - Tested and functional

### Naming Rules

| Rule | Example |
|------|---------|
| Lowercase letters, numbers, hyphens | `my-skill-v2` ✓ |
| Start with a letter | `skill1` ✓ / `1skill` ✗ |
| 1-64 characters | ✓ |
| No reserved prefixes | `claude-*`, `anthropic-*`, `openai-*` ✗ |

### Directory Structure

```
my-skill/
├── SKILL.md           # Required
├── scripts/           # For script-based skills
│   └── main.py
├── skill.wasm         # For WASM-based skills
└── resources/         # Optional data files
    └── templates.json
```

## Step 1: Validate Your Skill

```bash
openskills validate ./my-skill
```

Expected output:

```
Validating: my-skill
✓ SKILL.md found
✓ Valid YAML frontmatter
✓ Required fields present (name, description)
✓ Name format valid
✓ Description length OK
✓ Script/WASM entry point found
✓ No syntax errors

Skill is valid!
```

Fix any errors before proceeding.

## Step 2: Test Locally

```bash
# Run your skill
openskills run my-skill --input '{"test": "input"}'

# Serve and test via API
openskills serve --skills-dir .
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{"skill_name": "my-skill", "arguments": {"test": "input"}}'
```

## Step 3: Submit via Pull Request

### Fork the Registry

```bash
# Fork on GitHub, then clone
git clone https://github.com/YOUR-USERNAME/openskills-registry
cd openskills-registry
```

### Add Your Skill

```bash
# Create skill directory
mkdir -p skills/my-skill

# Copy your skill files
cp -r /path/to/my-skill/* skills/my-skill/
```

### Verify Structure

```
skills/my-skill/
├── SKILL.md
├── scripts/
│   └── main.py
└── resources/         # optional
    └── data.json
```

### Commit and Push

```bash
git add skills/my-skill
git commit -m "Add skill: my-skill"
git push origin main
```

### Create Pull Request

1. Go to your fork on GitHub
2. Click "Pull Request"
3. Title: `Add skill: my-skill`
4. Description:
   - What the skill does
   - Example usage
   - Any dependencies

## Pull Request Template

```markdown
## New Skill: my-skill

### Description
Brief description of what this skill does.

### Use Case
When should someone use this skill?

### Example Usage
```json
{"input": "example"}
```

### Dependencies
- Python 3.8+
- requests library

### Testing
- [ ] Validated with `openskills validate`
- [ ] Tested locally
- [ ] Example input/output verified

### Checklist
- [ ] SKILL.md has required fields
- [ ] Description is clear and helpful
- [ ] No sensitive data in skill
- [ ] Follows naming conventions
```

## Review Process

1. **Automated Checks**
   - SKILL.md format validation
   - Name conflict detection
   - WASM module validation (if present)
   - Security scanning

2. **Maintainer Review**
   - Code quality
   - Documentation completeness
   - Capability declarations
   - Security considerations

3. **Merge & Index**
   - PR merged as **UNVERIFIED**
   - Skill appears in registry index
   - Available via `openskills install`

4. **Verification**
   - After community testing
   - Maintainers may mark as **VERIFIED**

## Verification Criteria

To be marked VERIFIED:

- [ ] Valid SKILL.md with complete documentation
- [ ] Proper capability declarations
- [ ] No security vulnerabilities
- [ ] Tested functionality
- [ ] Clear usage examples
- [ ] Responsive maintainer

## Updating Your Skill

To update a published skill:

1. Make changes locally
2. Update version in metadata (if tracked)
3. Submit PR with changes
4. PR title: `Update skill: my-skill`

## Best Practices

### Documentation

```yaml
---
name: my-skill
description: |
  Does X for Y use cases.
  Use when you need to accomplish Z.
---

# My Skill

## Usage

Clear instructions on how to use...

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| input | string | Yes | The input to process |
| options | object | No | Optional settings |

## Examples

### Basic Usage
...

### Advanced Usage
...

## Error Handling

Common errors and how to resolve...
```

### Capabilities

Declare only what you need:

```yaml
capabilities:
  network: outbound    # Only if making external requests
  http: true          # Only if using HTTP host functions
  env_vars:           # Only vars you actually use
    - API_KEY
```

### Version Your Skill

Track versions in metadata:

```yaml
metadata:
  version: 1.2.0
  changelog: |
    1.2.0: Added new feature X
    1.1.0: Fixed bug Y
    1.0.0: Initial release
```

## Trusted Contributors

Trusted contributors can have repositories whitelisted for automatic syncing.

### Requirements

- Multiple verified skills
- Active maintenance
- Responsive to issues

### Request Process

1. Open issue: "Whitelist Request: {org/repo}"
2. Provide repository URL and skill list
3. Maintainers review and approve

Once whitelisted, your skills sync automatically.
