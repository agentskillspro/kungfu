# Best Practices

Guidelines for creating production-quality skills.

## Design Principles

### 1. Single Responsibility

Each skill should do one thing well.

**Good:**
- `pdf-to-text` - Extracts text from PDFs
- `text-summarizer` - Summarizes text
- `email-sender` - Sends emails

**Bad:**
- `document-processor` - Converts, summarizes, emails, and more

### 2. Clear Naming

Names should be descriptive and follow conventions.

| Pattern | Example | Use For |
|---------|---------|---------|
| `noun-action` | `pdf-converter` | Transformation skills |
| `verb-noun` | `send-email` | Action skills |
| `noun` | `calculator` | Utility skills |

### 3. Explicit Inputs/Outputs

Define clear schemas and document them.

```yaml
input_schema:
  type: object
  properties:
    text:
      type: string
      description: Text to process
      minLength: 1
      maxLength: 100000
  required: [text]
  additionalProperties: false
```

### 4. Graceful Degradation

Handle errors without crashing.

```python
def process(data):
    try:
        return do_work(data)
    except ExternalAPIError as e:
        return {"error": {"code": "API_ERROR", "message": str(e)}}
    except TimeoutError:
        return {"error": {"code": "TIMEOUT", "message": "Operation timed out"}}
```

## Documentation

### Write for the LLM

The LLM reads your SKILL.md to understand how to use the skill.

**Do:**
- Use clear, concise language
- Provide complete examples
- Explain edge cases
- Document all parameters

**Don't:**
- Use jargon without explanation
- Assume prior knowledge
- Skip examples

### Example-Driven Documentation

```markdown
## Examples

### Calculate Simple Expression
Input:
```json
{"expression": "2 + 3 * 4"}
```

Output:
```json
{"result": 14}
```

### Handle Division by Zero
Input:
```json
{"expression": "1 / 0"}
```

Output:
```json
{"error": {"code": "MATH_ERROR", "message": "Division by zero"}}
```
```

### Document Limitations

```markdown
## Limitations

- Maximum expression length: 1000 characters
- No variable support
- Floating point precision: 15 digits
- Timeout: 5 seconds for complex expressions
```

## Security

### Validate All Input

Never trust user input:

```python
def validate_url(url: str) -> str:
    """Validate URL is safe to fetch."""
    from urllib.parse import urlparse

    parsed = urlparse(url)

    # Only allow HTTP/HTTPS
    if parsed.scheme not in ('http', 'https'):
        raise ValueError(f"Invalid scheme: {parsed.scheme}")

    # Block internal networks
    if parsed.hostname in ('localhost', '127.0.0.1', '0.0.0.0'):
        raise ValueError("Cannot access localhost")

    # Block private IP ranges
    if is_private_ip(parsed.hostname):
        raise ValueError("Cannot access private networks")

    return url
```

### Sanitize Output

Don't leak sensitive information:

```python
def sanitize_error(error: Exception) -> str:
    """Sanitize error message for output."""
    message = str(error)

    # Remove file paths
    message = re.sub(r'/[\w/]+\.py', '[file]', message)

    # Remove potential secrets
    message = re.sub(r'api[_-]?key[=:]\s*\S+', 'api_key=[REDACTED]', message, flags=re.I)

    return message
```

### Least Privilege

Request only necessary capabilities:

```yaml
# Bad: requesting everything
capabilities:
  network: full
  http: true
  env_vars: ["*"]

# Good: specific requirements
capabilities:
  network: outbound
  http: true
  env_vars: ["API_KEY"]
```

## Performance

### Set Appropriate Timeouts

```yaml
runtime:
  timeout_ms: 10000  # 10 seconds for API calls
```

### Handle Large Inputs

```python
MAX_INPUT_SIZE = 1_000_000  # 1 MB

def read_input():
    input_json = os.environ.get('SKILL_INPUT', '')

    if len(input_json) > MAX_INPUT_SIZE:
        raise ValueError(f"Input too large: {len(input_json)} bytes")

    return json.loads(input_json)
```

### Stream When Possible

For large outputs, consider chunking:

```python
def process_large_file(path: str):
    """Process file in chunks."""
    results = []

    with open(path, 'r') as f:
        for i, chunk in enumerate(iter(lambda: f.read(8192), '')):
            results.append(process_chunk(chunk))

            # Yield progress periodically
            if i % 100 == 0:
                debug(f"Processed {i * 8192} bytes")

    return results
```

## Error Handling

### Use Error Codes

```python
class SkillError(Exception):
    def __init__(self, code: str, message: str, details: dict = None):
        self.code = code
        self.message = message
        self.details = details or {}

    def to_dict(self):
        return {
            "error": {
                "code": self.code,
                "message": self.message,
                "details": self.details
            }
        }


# Usage
raise SkillError(
    "VALIDATION_ERROR",
    "Invalid email format",
    {"field": "email", "value": email}
)
```

### Categorize Errors

| Category | Codes | User Action |
|----------|-------|-------------|
| Validation | `INVALID_INPUT`, `MISSING_FIELD` | Fix input |
| External | `API_ERROR`, `NETWORK_ERROR` | Retry later |
| Resource | `TIMEOUT`, `RATE_LIMITED` | Wait and retry |
| Internal | `INTERNAL_ERROR` | Report bug |

### Provide Actionable Messages

```python
# Bad
raise ValueError("Error")

# Good
raise SkillError(
    "RATE_LIMITED",
    "API rate limit exceeded. Try again in 60 seconds.",
    {"retry_after": 60}
)
```

## Testing

### Unit Tests

```python
# tests/test_skill.py
import json
from scripts.main import process, validate_input

def test_basic_processing():
    result = process({"query": "hello"})
    assert "results" in result
    assert len(result["results"]) > 0

def test_missing_required_field():
    with pytest.raises(ValueError, match="Missing required field"):
        validate_input({})

def test_invalid_input_type():
    with pytest.raises(ValueError, match="must be a string"):
        validate_input({"query": 123})
```

### Integration Tests

```python
def test_skill_via_cli():
    result = subprocess.run(
        ["python", "scripts/main.py"],
        input='{"query": "test"}',
        capture_output=True,
        text=True
    )

    assert result.returncode == 0
    output = json.loads(result.stdout)
    assert "results" in output
```

### Edge Case Tests

```python
@pytest.mark.parametrize("input,expected_error", [
    ('', "No input provided"),
    ('not json', "Invalid JSON"),
    ('null', "Input must be an object"),
    ('{"query": ""}', "query cannot be empty"),
    ('{"query": "' + 'x' * 100001 + '"}', "query too long"),
])
def test_error_cases(input, expected_error):
    result = subprocess.run(
        ["python", "scripts/main.py"],
        input=input,
        capture_output=True,
        text=True
    )

    output = json.loads(result.stdout)
    assert "error" in output
    assert expected_error in output["error"]["message"]
```

## Versioning

### Semantic Versioning

```yaml
metadata:
  version: 1.2.3
  # 1 = major (breaking changes)
  # 2 = minor (new features)
  # 3 = patch (bug fixes)
```

### Changelog

```yaml
metadata:
  version: 1.2.0
  changelog: |
    ## 1.2.0
    - Added support for PDF v2.0
    - Improved error messages

    ## 1.1.0
    - Added page range parameter
    - Fixed memory leak with large files

    ## 1.0.0
    - Initial release
```

### Backward Compatibility

When updating skills:

1. **Don't remove required parameters**
2. **Don't change output structure drastically**
3. **Deprecate before removing**

```yaml
input_schema:
  properties:
    query:
      type: string
    search_term:  # Deprecated alias
      type: string
      deprecated: true
      description: "Use 'query' instead"
```
