# What are Skills?

Skills are the fundamental building blocks of OpenSkills - reusable, portable capabilities that extend what LLMs can do.

## Anatomy of a Skill

A skill is a directory containing:

```
my-skill/
├── SKILL.md           # Required: manifest + instructions
├── scripts/           # Option A: Python/Bash scripts
│   └── main.py
├── skill.wasm         # Option B: WebAssembly module
└── resources/         # Optional: data files
    └── templates.json
```

### The SKILL.md File

Every skill must have a `SKILL.md` file with:

1. **YAML Frontmatter** - Machine-readable metadata
2. **Markdown Body** - Human/LLM-readable instructions

```yaml
---
name: email-composer
description: Composes professional emails. Use when you need to write emails.

# Optional: runtime configuration
runtime:
  timeout_ms: 30000

# Optional: input/output schemas
input_schema:
  type: object
  properties:
    recipient: {type: string}
    subject: {type: string}
    body: {type: string}
  required: [recipient, subject, body]
---

# Email Composer

Helps compose professional, well-structured emails.

## Usage

Provide the email details:
- `recipient`: Email address
- `subject`: Email subject line
- `body`: The main content

## Examples

### Formal Business Email
...

### Casual Follow-up
...
```

## Types of Skills

### Information Skills

Provide context or knowledge without executing code:

```yaml
---
name: company-policies
description: Company HR policies and procedures. Use when answering policy questions.
---

# Company Policies

## Vacation Policy
Employees receive 20 days PTO per year...

## Expense Policy
Submit expenses within 30 days...
```

These are "read-only" skills - the LLM just reads the content.

### Execution Skills

Run code and return results:

```yaml
---
name: calculator
description: Evaluates mathematical expressions safely.
---

# Calculator

Provide a math expression to evaluate.
```

With `scripts/main.py`:

```python
import json, os
data = json.loads(os.environ.get('SKILL_INPUT', '{}'))
result = eval(data['expression'])  # (with proper sandboxing)
print(json.dumps({"result": result}))
```

### Hybrid Skills

Combine documentation with execution:

```yaml
---
name: api-client
description: Makes requests to the company API. Use for data queries.
---

# Company API Client

## Available Endpoints

### GET /users
Returns list of users...

### POST /orders
Creates a new order...

## Authentication
Requires API key in COMPANY_API_KEY environment variable.
```

## Skill Properties

### Deterministic Contracts

Skills define explicit input/output schemas:

```yaml
input_schema:
  type: object
  properties:
    query:
      type: string
      description: Search query
      maxLength: 500
  required: [query]

output_schema:
  type: object
  properties:
    results:
      type: array
      items:
        type: object
        properties:
          title: {type: string}
          url: {type: string}
```

### Capability Requirements

Skills declare what permissions they need:

```yaml
capabilities:
  network: outbound    # Can make outbound HTTP requests
  http: true          # Has access to HTTP host functions
  env_vars:           # Can read these env vars
    - API_KEY
    - SECRET_TOKEN
```

### Resource Limits

Skills specify resource constraints:

```yaml
runtime:
  timeout_ms: 30000      # Max execution time
  max_memory_mb: 128     # Memory limit
  max_fuel: 10000000     # CPU instruction limit (WASM)
```

## Skill Lifecycle

```
┌─────────┐    ┌──────────┐    ┌──────────┐    ┌─────────┐
│ Author  │───▶│ Validate │───▶│ Publish  │───▶│ Install │
└─────────┘    └──────────┘    └──────────┘    └─────────┘
                                                    │
┌─────────┐    ┌──────────┐    ┌──────────┐         │
│ Result  │◀───│ Execute  │◀───│ Discover │◀────────┘
└─────────┘    └──────────┘    └──────────┘
```

1. **Author** - Create SKILL.md and implementation
2. **Validate** - Run `openskills validate` to check format
3. **Publish** - Submit to registry via PR or `openskills publish`
4. **Install** - Users install with `openskills install`
5. **Discover** - Runtime indexes skill in catalog
6. **Execute** - LLM triggers skill, runtime executes
7. **Result** - Output returned to LLM

## Best Practices

!!! tip "Keep Skills Focused"
    Each skill should do one thing well. A "pdf-to-text" skill is better than a "document-processor" that does everything.

!!! tip "Write Clear Descriptions"
    The description is what the LLM sees first. Make it clear when to use the skill.

!!! tip "Provide Examples"
    Include usage examples in the markdown body. LLMs learn from examples.

!!! tip "Handle Errors Gracefully"
    Return structured error responses, not stack traces.
