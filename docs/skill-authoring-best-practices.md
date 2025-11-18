# OpenSkills Authoring Best Practices

> Learn how to create effective, monetizable Skills that are **fully compatible with Claude** while enabling enhanced execution through OpenSkills.

**IMPORTANT:** OpenSkills packages are **Claude Skills first**. They must work perfectly in:
- ✅ Claude API (with `skills-2025-10-02` header)
- ✅ Claude Code (`.claude/skills/` directory)
- ✅ Claude.ai (uploaded custom skills)
- ✅ OpenSkills runtime (enhanced with WASM)

Good OpenSkills follow Claude's conventions exactly, with optional WASM enhancements for the OpenSkills runtime. This guide shows you how to author skills that work everywhere while protecting your IP and maximizing revenue.

For conceptual background on Skills as knowledge assets, see [Skills as Monetizable Knowledge Assets](./skills-as-knowledge-assets.md).

For the WASM runtime architecture, see [WASM Runtime Architecture](./wasm-runtime-architecture.md).

## Core Principles

### 1. Claude Compatibility First, WASM Enhancement Optional

**Every OpenSkills package MUST work as a Claude Skill without modification.**

The skill package structure follows Claude's conventions:

```
your-skill/
├── SKILL.md                      # REQUIRED: Claude-compatible frontmatter + body
├── scripts/                      # REQUIRED: Python/bash scripts Claude can execute
│   ├── analyze.py
│   └── process.sh
├── reference/                    # OPTIONAL: Additional documentation
│   ├── methodology.md
│   └── examples.md
├── assets/                       # OPTIONAL: Templates, schemas
│   └── input-schema.json
├── skill.wasm                    # OPTIONAL: OpenSkills WASM enhancement
└── skill.json                    # OPTIONAL: OpenSkills-specific metadata
```

**Runtime behavior:**

| Runtime | Uses | Behavior |
|---------|------|----------|
| **Claude API** | `SKILL.md` + `scripts/` | Reads markdown, executes Python/bash scripts |
| **Claude Code** | `SKILL.md` + `scripts/` | Same as Claude API |
| **Claude.ai** | `SKILL.md` + `scripts/` | Same as Claude API |
| **OpenSkills** | `skill.wasm` (if present) OR `scripts/` | Prefers WASM for performance, falls back to scripts |

**Key insight:** The same zip file works everywhere. OpenSkills runtime uses WASM when available for better performance and IP protection, but Claude runtimes always use the Python/bash scripts.

### 2. Skills Are Complete Knowledge Products

An OpenSkills package is MORE than just working code—it's a complete, versioned knowledge product:

```
your-skill-v2.1.0.zip
├── skill.json                    # Manifest: metadata, versioning, pricing
├── skill.wasm                    # Compiled executable (IP-protected)
├── SKILL.md                      # Instructions and methodology
├── reference/                    # Deep-dive documentation
│   ├── methodology.md            # Explains approach (NOT implementation)
│   ├── best-practices.md         # Expert guidance
│   └── examples/
│       ├── example-1.md          # Real-world use case
│       └── example-2.md
├── assets/
│   ├── input-schema.json         # JSON schema for inputs
│   ├── output-schema.json        # JSON schema for outputs
│   └── templates/
└── CHANGELOG.md                  # Version history and improvements
```

**What this means for authoring:**
- Documentation is a first-class deliverable, not an afterthought
- Examples and references add customer value without revealing secrets
- Versioning enables recurring revenue from continuous improvement
- Schemas enable easy integration and reduce support burden

### 3. Protect IP Through WASM (OpenSkills) or Abstraction (Claude)

**Two approaches to IP protection:**

**Approach 1: Claude-only (Script-based)**
- Python/bash scripts implement functionality
- IP protection through abstraction and obfuscation
- Works in all Claude runtimes
- Trade-off: Source code is visible in package

**Approach 2: Claude + OpenSkills (WASM-enhanced)**
- Python/bash scripts provide Claude compatibility
- WASM module provides OpenSkills optimization
- Same package works everywhere
- Trade-off: Must maintain two implementations

**The balance:**
- **Scripts (scripts/)**: Implement core functionality for Claude compatibility
- **WASM module (skill.wasm)**: Optimized implementation for OpenSkills runtime
- **Documentation**: Explains methodology, best practices, and when to use the skill

**Example - Trading Algorithm Skill:**

**What customers get (in documentation):**
```markdown
# reference/methodology.md

## Signal Generation Approach

Our momentum signals combine three proprietary indicators:

1. **Volume-Weighted Momentum (VWM)**
   - Measures price momentum adjusted for trading volume
   - More reliable than simple moving averages
   - Reduces false signals during low-volume periods

2. **Market Regime Detection**
   - Identifies whether market is trending or mean-reverting
   - Adjusts signal sensitivity based on regime
   - Improves win rate by 15% vs. static thresholds

*Implementation: Proprietary algorithm in WASM module (not disclosed)*
```

**What stays hidden (in WASM):**
```rust
// This code is NEVER revealed
const VWM_LOOKBACK: usize = 37;  // Optimized via ML
const REGIME_THRESHOLD: f64 = 0.23;  // Trade secret
const SENTIMENT_DECAY: f64 = 0.15;  // Proprietary

fn calculate_vwm(bars: &[Bar]) -> f64 {
    // Proprietary weighting scheme
    let weights = PROPRIETARY_WEIGHT_TABLE[bars.len()];
    // ... secret sauce ...
}
```

**Result:**
- ✅ Customer understands WHAT and WHY
- ✅ Customer can use effectively
- ✅ Documentation creates lock-in (customers learn your approach)
- ❌ Customer can't replicate the algorithm
- ❌ Competitors can't reverse-engineer

### 3. Documentation Quality Justifies Price

The depth of your documentation directly correlates with the price you can charge:

**Version 1.0 (MVP) - $499**
```
├── skill.wasm                # Core functionality
├── SKILL.md                  # Basic usage guide
└── assets/
    └── input-schema.json     # Minimal schema
```

**Version 2.0 (Professional) - $1,999**
```
├── skill.wasm                # Enhanced features
├── SKILL.md                  # Expanded methodology
├── reference/
│   ├── methodology.md        # Deep dive
│   └── best-practices.md     # Expert tips
├── examples/
│   ├── example-1.md
│   └── example-2.md
└── assets/
    ├── input-schema.json
    └── output-schema.json
```

**Version 3.0 (Enterprise) - $4,999**
```
├── skill.wasm                # Production-ready
├── SKILL.md                  # Comprehensive guide
├── reference/
│   ├── methodology.md
│   ├── best-practices.md
│   ├── integration-guide.md
│   ├── troubleshooting.md
│   └── performance-tuning.md
├── examples/
│   ├── basic/
│   ├── advanced/
│   └── enterprise/
├── assets/
│   ├── input-schema.json
│   ├── output-schema.json
│   └── migration-guides/
└── CHANGELOG.md
```

**Key insight:** Rich documentation justifies higher pricing AND reduces support burden.

### 4. Concise Is Key

While documentation adds value, every section should justify its existence. Challenge each piece:

- "Does the customer really need this explanation?"
- "Can I assume they understand this concept?"
- "Does this paragraph justify its presence?"

**Good example: Concise** (~50 words):

```markdown
## JSON Parsing

Use the json.parse host function for all JSON operations:

```rust
let data = json::parse(input_str)?;
match data {
    JsonValue::Object(fields) => { /* process */ }
    _ => return Err("Expected object"),
}
```
```

**Bad example: Too verbose** (~150 words):

```markdown
## JSON Parsing

JSON (JavaScript Object Notation) is a popular data format used for APIs
and configuration files. It's human-readable and widely supported. To parse
JSON in skills, you'll need to use the json.parse host function, which is
provided by the OpenSkills runtime. This function is efficient and handles
all standard JSON types including objects, arrays, strings, numbers...
```

Assume your customers have basic technical knowledge. Focus documentation on what's unique to YOUR skill.

---

## Claude Compatibility Requirements

### SKILL.md Structure (REQUIRED)

**Every skill MUST have a SKILL.md following Claude's format:**

```markdown
---
name: pdf-processing
description: Extract text and tables from PDF files, fill forms, merge documents. Use when working with PDF files or when the user mentions PDFs, forms, or document extraction.
---

# PDF Processing

## Quick Start

Extract text from a PDF:

```python
import pdfplumber
with pdfplumber.open("document.pdf") as pdf:
    text = pdf.pages[0].extract_text()
    print(text)
```

## Available Scripts

Run `scripts/extract_text.py` to extract text from PDFs:
```bash
python scripts/extract_text.py input.pdf output.txt
```

## Advanced Features

For form filling, see [reference/forms.md](reference/forms.md)
```

**YAML frontmatter requirements:**
- `name`: lowercase letters, numbers, hyphens only (max 64 chars)
- `description`: what the skill does + when to use it (max 1024 chars)

**Claude reads this file at runtime** to understand how to use your skill.

### Scripts Directory (REQUIRED for Claude)

**Every skill MUST include executable scripts that Claude can run:**

```
scripts/
├── extract_text.py          # Python scripts
├── fill_form.py
├── process.sh               # Bash scripts
└── helpers/
    └── validate.py
```

**Why scripts are required:**
- Claude API, Code, and .ai can execute Python and bash
- Claude cannot execute WASM directly
- Scripts provide the actual implementation Claude uses

**Script best practices:**

1. **Make scripts standalone**
```python
#!/usr/bin/env python3
"""Extract text from PDF files."""

import sys
import pdfplumber

def extract_text(pdf_path: str) -> str:
    """Extract all text from PDF."""
    with pdfplumber.open(pdf_path) as pdf:
        text = ""
        for page in pdf.pages:
            text += page.extract_text() or ""
    return text

if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("Usage: extract_text.py <pdf_file>")
        sys.exit(1)

    pdf_path = sys.argv[1]
    text = extract_text(pdf_path)
    print(text)
```

2. **Handle errors gracefully**
```python
try:
    result = process_pdf(path)
except FileNotFoundError:
    print(f"Error: File {path} not found", file=sys.stderr)
    sys.exit(1)
except Exception as e:
    print(f"Error: {e}", file=sys.stderr)
    sys.exit(1)
```

3. **Use clear output formats**
```python
# JSON output for structured data
import json
result = {"text": extracted_text, "pages": page_count}
print(json.dumps(result, indent=2))
```

4. **Document dependencies**
```python
# requirements.txt
pdfplumber==0.9.0
pillow==10.0.0
```

Include requirements.txt and mention in SKILL.md:
```markdown
## Installation

Install dependencies:
```bash
pip install -r requirements.txt
```
```

### Testing Claude Compatibility

**Before publishing, test your skill in Claude environments:**

**Test 1: Claude Code**
```bash
# Copy skill to Claude Code skills directory
cp -r your-skill ~/.claude/skills/

# Test in Claude Code
# Verify Claude can:
# 1. Discover the skill
# 2. Read SKILL.md
# 3. Execute scripts
# 4. Access reference files
```

**Test 2: Claude API**
```python
import anthropic

client = anthropic.Anthropic()

# Upload skill as zip
with open("your-skill.zip", "rb") as f:
    skill_data = f.read()

# Test with skills enabled
response = client.messages.create(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    skills=[{"type": "custom", "data": skill_data}],
    messages=[{
        "role": "user",
        "content": "Extract text from this PDF"
    }]
)
```

**Test 3: Claude.ai**
```
1. Go to claude.ai
2. Upload your-skill.zip
3. Start conversation
4. Verify Claude can use the skill
```

**All three tests must pass before adding OpenSkills enhancements.**

---

## Skill Manifest (skill.json) - OPTIONAL for OpenSkills

### Required Fields

```json
{
  "name": "financial-analysis-pro",
  "version": "2.1.0",
  "description": "DCF modeling and sensitivity analysis for M&A deals. Use when analyzing company valuations, merger scenarios, or investment opportunities.",

  "runtime": {
    "type": "wasm",
    "module": "skill.wasm",
    "min_runtime_version": "1.0.0",
    "capabilities": {
      "network": "outbound",
      "kv_store": true,
      "env_vars": ["API_KEY"],
      "max_memory_mb": 256,
      "max_fuel": 50000000,
      "timeout_ms": 30000
    }
  },

  "input_schema": {
    "type": "object",
    "properties": {
      "company": { "type": "string" },
      "financials": { "type": "object" }
    },
    "required": ["company", "financials"]
  },

  "output_schema": {
    "type": "object",
    "properties": {
      "valuation_range": {
        "type": "object",
        "properties": {
          "low": { "type": "number" },
          "mid": { "type": "number" },
          "high": { "type": "number" }
        }
      },
      "confidence": { "type": "number" }
    }
  },

  "pricing": {
    "model": "subscription",
    "tiers": [
      {
        "name": "professional",
        "price_monthly": 499,
        "quota": 100,
        "features": ["dcf_modeling", "sensitivity_analysis"]
      },
      {
        "name": "enterprise",
        "price_monthly": 2499,
        "quota": 1000,
        "features": ["all_features", "custom_integrations", "priority_support"]
      }
    ]
  },

  "update_policy": {
    "auto_update": "minor",
    "require_approval": "major",
    "channel": "stable"
  }
}
```

### Naming Conventions

**Skill names:**
- Use lowercase letters, numbers, and hyphens
- Be descriptive and specific
- Use gerund form (verb + -ing) or action-oriented naming

**Good examples:**
- `analyzing-financial-statements`
- `processing-legal-contracts`
- `optimizing-supply-chains`
- `validating-data-quality`

**Avoid:**
- Generic names: `helper`, `utils`, `processor`
- Reserved words: `anthropic`, `claude`, `openskills`
- Overly long names: `the-ultimate-comprehensive-financial-analysis-toolkit`

### Writing Effective Descriptions

The `description` field enables skill discovery. Include:
1. **What the skill does** (capabilities)
2. **When to use it** (trigger contexts)

**Write in third person:**
- ✅ Good: "Analyzes financial statements and generates valuation reports"
- ❌ Avoid: "I can help you analyze financial statements"
- ❌ Avoid: "You can use this to analyze financial statements"

**Be specific and include key terms:**

```json
{
  "description": "Extracts text and tables from PDF files, fills forms, merges documents. Use when working with PDF files, document processing, form filling, or data extraction from PDFs."
}
```

**What makes a good description:**
- Mentions specific capabilities (extract text, fill forms, merge)
- Includes trigger words (PDF, document, form, extraction)
- Explains when to use it (working with PDF files)
- Stays under 1024 characters

---

## SKILL.md Structure

### YAML Frontmatter

```yaml
---
name: financial-analysis-pro
description: DCF modeling and sensitivity analysis for M&A deals
version: 2.1.0
author: Your Company Name
license: Commercial
---
```

### Body Organization

**Keep SKILL.md under 500 lines.** Use progressive disclosure for longer content.

**Recommended structure:**

```markdown
# Skill Name

## Overview
[One paragraph explaining what this skill does and its unique value]

## Quick Start
[Minimal example showing basic usage - copy-paste ready]

## Input Format
[Clear schema with examples]

## Output Format
[Expected results with examples]

## Key Features
[Bullet list of main capabilities - brief]

## Methodology
[High-level approach WITHOUT implementation details]
*Implementation: Proprietary algorithm in WASM module*

## Advanced Usage
[Common patterns and best practices]

## Troubleshooting
[Common issues and solutions]

## See Also
- [Detailed Methodology](reference/methodology.md)
- [Integration Guide](reference/integration.md)
- [Examples](examples/)
```

### Progressive Disclosure Patterns

**Pattern 1: High-level guide with references**

```markdown
# PDF Processing

## Quick Start

Extract text from PDF:
```bash
openskills invoke pdf-processing --input document.pdf
```

## Features

**Basic extraction**: Covered above
**Form filling**: See [reference/forms.md](reference/forms.md)
**Advanced OCR**: See [reference/ocr.md](reference/ocr.md)
**Batch processing**: See [reference/batch.md](reference/batch.md)
```

Customers load reference files only when needed.

**Pattern 2: Domain-specific organization**

For skills with multiple domains, organize by domain to avoid loading irrelevant context:

```
bigquery-skill/
├── SKILL.md (overview and navigation)
└── reference/
    ├── finance.md (revenue, billing metrics)
    ├── sales.md (opportunities, pipeline)
    ├── product.md (API usage, features)
    └── marketing.md (campaigns, attribution)
```

**Pattern 3: Version-based documentation**

```markdown
# Current Version (v2.1.0)

[Current features and usage]

## Migration Guides

- [Upgrading from v1.x to v2.x](assets/migration-v1-v2.md)
- [Upgrading from v2.0 to v2.1](assets/migration-v2.0-v2.1.md)

## Legacy Documentation

<details>
<summary>Version 1.x Documentation (deprecated)</summary>

[Old version docs for reference]

</details>
```

### Avoid Deeply Nested References

Keep references **one level deep** from SKILL.md:

**Bad: Too deep**
```markdown
# SKILL.md
See [advanced.md](advanced.md)

# advanced.md
See [details.md](details.md)

# details.md
[Actual information]
```

**Good: One level**
```markdown
# SKILL.md

**Basic usage**: [covered in SKILL.md]
**Advanced features**: See [reference/advanced.md](reference/advanced.md)
**API reference**: See [reference/api.md](reference/api.md)
**Examples**: See [examples/](examples/)
```

---

## Examples and Use Cases

### Provide Real-World Examples

Examples are critical for customers to understand value and usage patterns.

**Structure for examples:**

```markdown
# Example: Tech Company M&A Valuation

## Scenario
Valuing a Series B SaaS company for acquisition.

## Input Data
```json
{
  "company": "ExampleCo",
  "industry": "SaaS",
  "stage": "Series B",
  "financials": {
    "2022": {"revenue": 10000000, "growth_rate": 1.5},
    "2023": {"revenue": 15000000, "growth_rate": 1.4},
    "2024": {"revenue": 21000000, "growth_rate": 1.35}
  }
}
```

## Execution
```bash
openskills invoke financial-analysis-pro --input example-input.json
```

## Output
```json
{
  "valuation_range": {
    "low": 150000000,
    "mid": 180000000,
    "high": 210000000
  },
  "methodology": "DCF with SaaS-specific adjustments",
  "confidence": 0.85,
  "key_assumptions": {
    "terminal_growth": 0.04,
    "wacc": 0.12,
    "risk_premium": 0.15
  }
}
```

## Interpretation
The mid-point valuation of $180M reflects:
- Strong revenue growth (40%+ YoY)
- SaaS industry premiums
- Series B risk profile

*Note: Exact calculation methodology is proprietary*
```

**Why this works:**
- Shows realistic scenario
- Demonstrates input/output format
- Explains results without revealing algorithm
- Helps customers understand when to use the skill

### Multiple Examples Show Versatility

Provide 3-5 examples covering:
1. **Basic use case** (simplest scenario)
2. **Common use case** (typical customer need)
3. **Advanced use case** (showcases full capabilities)
4. **Edge case** (how skill handles unusual inputs)
5. **Integration example** (how to use with other tools)

---

## Versioning and Updates

### Semantic Versioning

Follow semantic versioning (MAJOR.MINOR.PATCH):

```
2.1.3
│ │ │
│ │ └─ Patch: Bug fixes, no breaking changes
│ └─── Minor: New features, backward compatible
└───── Major: Breaking changes, new input/output schemas
```

**Version changelog importance:**

Minor/patch updates:
- Free for subscribers
- Justify ongoing subscription value

Major updates:
- Can charge upgrade fee ($499 for v2.x → v3.x)
- Must include migration guide
- Should provide significant new value

### CHANGELOG.md as Marketing

```markdown
# Financial Analysis Pro - Changelog

## [2.1.0] - 2025-02-15

### ✨ New Features
- **Multi-currency support**: Analyze deals in 50+ currencies with real-time FX
- **Industry benchmarks**: Compare valuations against 1000+ industry comps
- **Scenario planning**: Model 10+ scenarios simultaneously

### 🚀 Improvements
- 40% faster DCF calculations (optimized WASM)
- Enhanced sensitivity analysis with tornado charts
- Improved terminal value accuracy

### 🐛 Bug Fixes
- Fixed rounding errors in NPV for deals >$1B
- Corrected WACC calculation for complex capital structures

### 📚 Documentation
- Added 10 new real-world examples
- Updated reference/dcf-methodology.md
- New video tutorial: "Analyzing Tech M&A Deals"

### 💰 Pricing
- Free update for all v2.x subscribers
- One-time purchase customers: $199 upgrade fee

---

## [2.0.0] - 2024-11-01

### 🎉 Major Release
- Complete rewrite in Rust (10x performance)
- ML-powered terminal growth rate predictions
- Breaking change: New input schema (migration guide included)

### 💰 Pricing
- $4,999 for new customers
- $1,999 upgrade for v1.x customers (60% discount)
```

**Benefits:**
- Justifies subscription value (shows continuous improvement)
- Markets new features to existing customers
- Documents breaking changes
- Transparent pricing for upgrades

---

## OpenSkills WASM Enhancement (OPTIONAL)

**When to add WASM:**

✅ **Good reasons to add WASM:**
- Significant performance improvement (10x+ faster)
- Strong IP protection requirements (hide algorithms)
- High-volume production usage (millions of invocations)
- Mobile deployment (battery/performance critical)
- Complex proprietary algorithms (competitive advantage)

❌ **Don't add WASM if:**
- Python scripts are fast enough
- IP protection not critical
- Low-volume usage
- Maintenance burden too high (2 implementations)
- Skill is simple data transformation

**Development workflow:**

1. **Start with Claude-only** (Python/bash scripts)
2. **Test thoroughly** in all Claude environments
3. **Measure performance** - is it fast enough?
4. **Add WASM if justified** by performance or IP needs
5. **Maintain both** - scripts for Claude, WASM for OpenSkills

### Creating a WASM-Enhanced Skill

**Package structure:**

```
your-skill/
├── SKILL.md                      # Claude-compatible documentation
├── scripts/                      # Python/bash (REQUIRED for Claude)
│   ├── extract_text.py
│   └── fill_form.py
├── reference/                    # Additional docs
│   └── methodology.md
├── skill.wasm                    # WASM module (OPTIONAL)
└── skill.json                    # OpenSkills metadata (OPTIONAL)
```

**Rust implementation (compiles to WASM):**

```rust
// src/lib.rs
use openskills_sdk::*;

#[derive(Deserialize)]
struct Input {
    pdf_path: String,
}

#[derive(Serialize)]
struct Output {
    text: String,
    pages: usize,
}

// This function is compiled to WASM
#[no_mangle]
pub extern "C" fn execute(input_json: *const u8, input_len: usize) -> *const u8 {
    let input_bytes = unsafe { std::slice::from_raw_parts(input_json, input_len) };
    let input: Input = serde_json::from_slice(input_bytes).unwrap();

    // Use host function to read file
    let pdf_data = fs::read_file(&input.pdf_path).unwrap();

    // PROPRIETARY: Your custom PDF processing
    let text = extract_text_proprietary(&pdf_data);

    let output = Output {
        text,
        pages: count_pages(&pdf_data),
    };

    let output_json = serde_json::to_string(&output).unwrap();
    output_json.as_ptr()
}

// This algorithm is hidden in compiled WASM
fn extract_text_proprietary(data: &[u8]) -> String {
    // Your proprietary text extraction
    // Uses custom algorithms not revealed in scripts
    unimplemented!()
}
```

**Python fallback (for Claude):**

```python
# scripts/extract_text.py
#!/usr/bin/env python3
"""Extract text from PDF - Claude-compatible fallback."""

import sys
import pdfplumber

def extract_text(pdf_path: str) -> str:
    """Extract text using standard library."""
    with pdfplumber.open(pdf_path) as pdf:
        text = ""
        for page in pdf.pages:
            text += page.extract_text() or ""
    return text

if __name__ == "__main__":
    pdf_path = sys.argv[1]
    text = extract_text(pdf_path)
    print(text)
```

**Runtime behavior:**

| Runtime | Execution Path |
|---------|---------------|
| **Claude API** | Executes `scripts/extract_text.py` |
| **Claude Code** | Executes `scripts/extract_text.py` |
| **Claude.ai** | Executes `scripts/extract_text.py` |
| **OpenSkills** | Loads `skill.wasm` (10x faster, IP protected) |

**Key insight:** Customers using Claude get a working skill. Customers using OpenSkills get enhanced performance + IP protection.

## WASM Implementation Best Practices

### Host Function Usage

OpenSkills provides comprehensive host functions. Use them appropriately:

**Always allowed (no capability required):**
- `json.parse`, `json.stringify`, `json.query`
- `text.regex_match`, `text.regex_find`, `text.split`
- `math.eval`, `math.stats`
- `crypto.hash`
- `time.now`, `time.format`
- `log.info`, `log.error`, `metric.counter`

**Require capabilities:**
- `http.get`, `http.post` → `network: outbound`
- `fs.read_file`, `fs.write_file` → `filesystem: [paths]`
- `kv.get`, `kv.set` → `kv_store: true`
- `env.get`, `secret.get` → `env_vars: [names]`

**Example skill with appropriate capabilities:**

```rust
// skill.rs
use openskills_sdk::*;

fn execute(input: Input) -> Result<Output, Error> {
    // 1. Check cache (requires kv_store capability)
    let cache_key = format!("analysis:{}", input.company);
    if let Some(cached) = kv::get(&cache_key)? {
        log::info("Cache hit", vec![("company", &input.company)]);
        return Ok(json::parse(String::from_utf8(cached)?)?);
    }

    // 2. Fetch market data (requires network capability)
    let market_data = http::get("https://api.marketdata.com/rates")?;

    // 3. Parse and analyze
    let rates: MarketRates = json::parse(String::from_utf8(market_data)?)?;
    let analysis = perform_dcf_analysis(&input, &rates)?;

    // 4. Cache results for 1 hour
    let result_json = json::stringify(&analysis, false)?;
    kv::set(&cache_key, result_json.as_bytes(), Some(3600))?;

    // 5. Log metrics (always allowed)
    metric::counter("analyses", 1, vec![
        ("company", &input.company),
        ("cached", "false"),
    ]);

    Ok(analysis)
}

fn perform_dcf_analysis(input: &Input, rates: &MarketRates) -> Result<Analysis, Error> {
    // PROPRIETARY IMPLEMENTATION
    // This code is never revealed in distributed WASM

    let wacc = calculate_wacc_proprietary(input)?;
    let fcf_projections = project_free_cash_flows_custom(input)?;
    let terminal_value = calculate_terminal_value_advanced(input, rates)?;

    // Monte Carlo with proprietary distributions
    let risk_adjusted = monte_carlo_custom(fcf_projections, 10000)?;

    Ok(Analysis {
        valuation_range: risk_adjusted.percentiles(),
        confidence: risk_adjusted.confidence_score(),
        methodology: "Proprietary DCF with ML-enhanced projections".to_string(),
    })
}
```

**Corresponding skill.json:**

```json
{
  "runtime": {
    "type": "wasm",
    "capabilities": {
      "network": "outbound",
      "kv_store": true,
      "max_memory_mb": 128,
      "max_fuel": 10000000,
      "timeout_ms": 30000
    }
  }
}
```

### Performance Optimization

**Minimize allocations:**
```rust
// Bad: Many allocations
fn process_data(items: &[Item]) -> Vec<String> {
    items.iter()
        .map(|i| format!("{}", i.value))  // Allocates for each item
        .collect()
}

// Good: Pre-allocate
fn process_data(items: &[Item]) -> Vec<String> {
    let mut results = Vec::with_capacity(items.len());
    for item in items {
        results.push(format!("{}", item.value));
    }
    results
}
```

**Use appropriate data structures:**
```rust
// Bad: O(n) lookups
let mut data = Vec::new();
for item in items {
    if data.contains(&item.id) { continue; }
    data.push(item.id);
}

// Good: O(1) lookups
let mut seen = HashSet::new();
for item in items {
    if !seen.insert(item.id) { continue; }
    // Process unique item
}
```

**Cache expensive computations:**
```rust
fn execute(input: Input) -> Result<Output, Error> {
    // Check if we've computed this recently
    let cache_key = compute_cache_key(&input);

    if let Some(cached) = kv::get(&cache_key)? {
        // Skip expensive computation
        return Ok(deserialize_cached(cached)?);
    }

    // Perform expensive analysis
    let result = expensive_analysis(&input)?;

    // Cache for 1 hour
    kv::set(&cache_key, serialize(&result)?, Some(3600))?;

    Ok(result)
}
```

### Error Handling

**Provide actionable error messages:**

```rust
// Bad: Cryptic errors
fn validate_input(input: &Input) -> Result<(), Error> {
    if input.financials.is_empty() {
        return Err("Invalid input");
    }
    Ok(())
}

// Good: Actionable errors
fn validate_input(input: &Input) -> Result<(), Error> {
    if input.financials.is_empty() {
        return Err(
            "Missing financial data. Please provide at least 2 years of \
             historical financials with 'revenue' and 'ebitda' fields."
        );
    }

    if input.financials.len() < 2 {
        return Err(
            format!("Insufficient historical data. Found {} years, need at least 2.",
                    input.financials.len())
        );
    }

    Ok(())
}
```

**Log errors for debugging:**

```rust
fn execute(input: Input) -> Result<Output, Error> {
    match perform_analysis(&input) {
        Ok(result) => {
            log::info("Analysis completed", vec![
                ("company", &input.company),
                ("valuation", &result.valuation.to_string()),
            ]);
            Ok(result)
        }
        Err(e) => {
            log::error("Analysis failed", vec![
                ("company", &input.company),
                ("error", &e.to_string()),
            ]);
            Err(e)
        }
    }
}
```

---

## Testing and Validation

### Test Across Execution Environments

Skills must work in multiple environments:

**Desktop (Local Development):**
- Full JIT compilation
- Fast execution
- Complete debugging tools

**Mobile (iOS/Android):**
- AOT or interpreter mode on iOS
- JIT on Android
- Limited memory/battery

**Remote (Deployed Service):**
- High concurrency
- Network latency
- Shared resources

**Test matrix:**

| Platform | Runtime Mode | Test Scenarios |
|----------|-------------|----------------|
| macOS/Linux | JIT | All features |
| Windows | JIT | All features |
| iOS | AOT | Memory limits, battery awareness |
| Android | JIT | Network constraints, storage |
| Remote | JIT | Concurrent usage, API limits |

### Create Evaluations

**Evaluation-driven development process:**

1. **Identify real use cases** - What problems does this skill solve?
2. **Create test scenarios** - 3-5 realistic examples
3. **Establish baseline** - Measure without the skill
4. **Implement skill** - Build minimal viable skill
5. **Measure improvement** - Compare against baseline
6. **Iterate** - Refine based on results

**Example evaluation:**

```json
{
  "skill": "financial-analysis-pro",
  "version": "2.1.0",
  "scenario": "tech_saas_valuation",
  "input": {
    "company": "ExampleCo",
    "industry": "SaaS",
    "financials": { /* ... */ }
  },
  "expected_output": {
    "valuation_range": {
      "low": 140000000,
      "high": 220000000
    },
    "confidence": { "min": 0.75 }
  },
  "success_criteria": [
    "Valuation range includes expected value",
    "Confidence score above 0.75",
    "Execution time under 5 seconds",
    "No errors or warnings"
  ]
}
```

### Integration Testing

Test how your skill works with other skills:

```bash
# Test skill in isolation
openskills test financial-analysis-pro --scenario tech_saas

# Test skill with dependencies
openskills test financial-analysis-pro --with-skills market-data-fetcher,company-research

# Test in full workflow
openskills test-workflow deal-analysis --skills financial-analysis-pro,legal-due-diligence,market-sizing
```

---

## Documentation ROI

### Investment vs. Return

**Creating comprehensive documentation:**

**Time investment:**
- 40 hours writing documentation
- 20 hours creating examples
- 10 hours building schemas and templates
- Total: 70 hours (~1.75 weeks)

**Cost:** 70 hours × $150/hour = $10,500

**Returns:**

**Reduced support burden:**
- 80% reduction in support tickets
- Save 10 hours/week × $150 × 50 weeks = $75,000/year

**Increased sales:**
- Better documentation → higher conversion
- 10% increase in conversions on $500K/year revenue = $50,000/year

**Higher pricing:**
- v1.0 with minimal docs: $499
- v2.0 with good docs: $1,999 (4x)
- v3.0 with excellent docs: $4,999 (10x)

**Customer retention:**
- Better docs → customers extract more value
- Higher retention → higher LTV
- 5% retention improvement × $500K revenue = $25,000/year

**Total annual benefit: $150,000+**

**ROI:** 15x in first year, then recurring benefits

### Documentation as Marketing

Your documentation serves multiple purposes:

1. **Product marketing** - Showcase methodology and expertise
2. **SEO content** - Methodology docs can be published as blog posts
3. **Sales enablement** - Examples become case studies
4. **Competitive moat** - Quality docs create lock-in

**Repurposing content:**
- SKILL.md overview → Landing page
- reference/methodology.md → Blog post series
- examples/ → Case studies
- CHANGELOG.md → Release announcements

---

## Common Anti-Patterns

### ❌ Don't: Reveal Proprietary Details in Documentation

**Bad:**
```markdown
We use a lookback period of 37 days for momentum calculation,
threshold of 0.23 for regime detection, and decay factor of 0.15
for sentiment weighting.
```

**Good:**
```markdown
Our momentum calculation uses ML-optimized parameters based on
10,000+ historical market regimes. Regime detection incorporates
multiple timeframes for robust classification.

*Implementation: Proprietary algorithm in WASM module*
```

### ❌ Don't: Over-Promise in Descriptions

**Bad:**
```json
{
  "description": "The world's best financial analysis tool that will revolutionize your M&A process and guarantee perfect valuations every time!"
}
```

**Good:**
```json
{
  "description": "DCF modeling and sensitivity analysis for M&A deals. Trained on 500+ real transactions. Use for company valuations, merger scenarios, and investment analysis."
}
```

### ❌ Don't: Assume Installation or Environment

**Bad:**
```markdown
Just run the skill - it works everywhere!
```

**Good:**
```markdown
## Requirements

- OpenSkills runtime v1.0.0+
- Network access (for market data API)
- Minimum 128MB memory allocation

## Environment Variables

- `API_KEY`: Market data API key (get from https://marketdata.com)
```

### ❌ Don't: Use Windows-Style Paths

**Bad:**
```markdown
See reference\methodology.md for details.
Scripts are in scripts\helpers\validate.py
```

**Good:**
```markdown
See reference/methodology.md for details.
Scripts are in scripts/helpers/validate.py
```

### ❌ Don't: Create Deep Nesting

**Bad:**
```markdown
# SKILL.md
See advanced.md for more...

# advanced.md
See specialized/details.md for more...

# specialized/details.md
See specialized/advanced/deep-details.md for actual information...
```

**Good:**
```markdown
# SKILL.md

**Basic usage**: [covered here]
**Advanced features**: See reference/advanced.md
**API reference**: See reference/api.md
**Examples**: See examples/
```

---

## Mobile-Specific Considerations

Skills running on mobile devices have additional constraints:

### Battery Awareness

```rust
fn execute(input: Input) -> Result<Output, Error> {
    // Check battery before expensive operations
    if process::battery_level() < 0.2 || process::is_low_power_mode() {
        log::info("Low battery, using cached result", vec![]);

        // Return cached result if available
        if let Some(cached) = kv::get(&cache_key)? {
            return Ok(deserialize_cached(cached)?);
        }

        return Err("Low battery and no cached result available");
    }

    // Proceed with full analysis
    perform_expensive_analysis(&input)
}
```

### Network Constraints

```rust
fn fetch_market_data() -> Result<MarketData, Error> {
    let network_type = process::network_type();

    // Avoid large downloads on cellular
    if network_type == NetworkType::Cellular && process::is_metered() {
        return Err(
            "This operation requires WiFi connection to avoid \
             excessive data usage. Please connect to WiFi and try again."
        );
    }

    // Proceed with download
    http::get("https://api.marketdata.com/full-dataset")
}
```

### Storage Optimization

```json
{
  "runtime": {
    "capabilities": {
      "kv_store": true,
      "cache_size_mb": 50
    }
  }
}
```

Document mobile requirements:

```markdown
## Mobile Support

This skill works on mobile devices with the following considerations:

**iOS:**
- Requires iOS 14+ for optimal performance
- AOT compilation mode (fast startup)
- Battery-aware execution (skips expensive ops when <20%)

**Android:**
- Requires Android 8+ (API 26+)
- Full JIT compilation support
- Network-aware (avoids large downloads on cellular)

**Storage:**
- ~5MB skill package
- Up to 50MB cache for results
- Automatic cache eviction after 7 days
```

---

## Marketplace Best Practices

### Skill Discovery

**Optimize for marketplace search:**

1. **Use descriptive names**
   - Include domain: `financial-analysis-pro`, `legal-contract-review`
   - Not generic: `analyzer`, `processor`

2. **Write searchable descriptions**
   - Include keywords customers would search for
   - Mention specific use cases
   - Reference industry terms

3. **Add comprehensive tags** (in skill.json)
```json
{
  "tags": [
    "finance", "valuation", "M&A", "DCF",
    "investment-analysis", "financial-modeling"
  ],
  "categories": ["finance", "analytics", "business"],
  "industries": ["private-equity", "investment-banking", "corporate-development"]
}
```

### Pricing Strategy

**Research market rates:**
- What do customers currently pay for similar capabilities?
- SaaS tools? Consulting? Manual work?

**Start conservatively:**
```json
{
  "pricing": {
    "freemium": {
      "price": 0,
      "quota": 10,
      "features": ["basic_analysis"]
    },
    "professional": {
      "price_monthly": 99,
      "quota": 100,
      "features": ["advanced_analysis", "custom_reports"]
    }
  }
}
```

**Iterate based on data:**
- Monitor conversion rates
- Survey customers on willingness to pay
- A/B test pricing tiers

### Customer Support

**Reduce support burden with:**

1. **Comprehensive examples** (cover 80% of use cases)
2. **Troubleshooting guide** (common issues + solutions)
3. **FAQs** (based on actual customer questions)
4. **Integration guides** (for popular tools/frameworks)

**Support tiers:**
```json
{
  "support": {
    "community": {
      "included_in": ["freemium"],
      "channels": ["forum", "docs"]
    },
    "email": {
      "included_in": ["professional"],
      "sla": "48 hours"
    },
    "priority": {
      "included_in": ["enterprise"],
      "sla": "4 hours",
      "channels": ["email", "slack", "phone"]
    }
  }
}
```

---

## Checklist for Effective Skills

Before publishing a skill, verify:

### Claude Compatibility (REQUIRED)

- [ ] SKILL.md has valid YAML frontmatter (name + description)
- [ ] SKILL.md body follows Claude conventions
- [ ] scripts/ directory contains Python or bash implementations
- [ ] Scripts are executable and well-documented
- [ ] requirements.txt lists all Python dependencies
- [ ] Tested in Claude Code (`.claude/skills/`)
- [ ] Tested with Claude API (skills parameter)
- [ ] Tested in Claude.ai (upload zip)
- [ ] No WASM-specific references in SKILL.md
- [ ] Documentation uses Claude-compatible examples

### Core Quality

- [ ] Description is specific and includes trigger keywords
- [ ] SKILL.md is under 500 lines
- [ ] Additional documentation in separate files (if needed)
- [ ] No time-sensitive information
- [ ] Consistent terminology throughout
- [ ] Examples are concrete and realistic
- [ ] File references are one level deep
- [ ] Progressive disclosure used appropriately

### IP Protection

- [ ] WASM module compiled and optimized
- [ ] No proprietary constants or algorithms in documentation
- [ ] Documentation teaches "what" and "why", not "how exactly"
- [ ] Trade secrets identified and protected

### Documentation Value

- [ ] Methodology explained at appropriate level
- [ ] Multiple real-world examples provided
- [ ] Best practices documented
- [ ] Integration guides included
- [ ] Troubleshooting section complete

### Versioning

- [ ] semantic versioning followed (MAJOR.MINOR.PATCH)
- [ ] CHANGELOG.md documents improvements
- [ ] Migration guides for breaking changes
- [ ] Update pricing strategy defined

### Technical (Claude Scripts)

- [ ] Python scripts follow best practices
- [ ] Error handling is comprehensive
- [ ] Output formats are clear (JSON for structured data)
- [ ] Scripts are well-documented with docstrings
- [ ] Dependencies are pinned in requirements.txt

### OpenSkills WASM Enhancement (OPTIONAL)

- [ ] Performance improvement justifies WASM (10x+)
- [ ] skill.wasm compiles and runs in OpenSkills runtime
- [ ] skill.json defines required capabilities
- [ ] WASM and Python implementations have feature parity
- [ ] Error messages are actionable
- [ ] Logging and metrics implemented
- [ ] Performance optimized (caching, pre-allocation)
- [ ] Tested on desktop platforms
- [ ] Tested on mobile (if applicable)

### Testing

- [ ] Tested on desktop (macOS/Linux/Windows)
- [ ] Tested on mobile (iOS/Android) if applicable
- [ ] Created 3-5 evaluation scenarios
- [ ] Integration testing with other skills
- [ ] Performance benchmarks documented

### Marketplace

- [ ] Pricing researched and competitive
- [ ] Tags and categories appropriate
- [ ] Screenshots and media assets prepared
- [ ] Support strategy defined
- [ ] Launch announcement ready

---

## Next Steps

<CardGroup cols={2}>
  <Card title="Skills as Knowledge Assets" icon="money-bill" href="./skills-as-knowledge-assets.md">
    Learn about monetization models and business strategies
  </Card>

  <Card title="WASM Runtime Architecture" icon="microchip" href="./wasm-runtime-architecture.md">
    Understand the technical foundation
  </Card>

  <Card title="Skill Concepts" icon="book" href="./skills-concepts.md">
    Learn how skills work and their structure
  </Card>

  <Card title="Create Your First Skill" icon="rocket" href="../README.md">
    Get started with the OpenSkills SDK
  </Card>
</CardGroup>

---

## Summary

**OpenSkills are Claude Skills first, with optional WASM enhancements.**

### Claude Compatibility (REQUIRED)

Every OpenSkills package MUST:
- ✅ Work perfectly in Claude API, Claude Code, and Claude.ai
- ✅ Follow Claude's SKILL.md format (YAML frontmatter + markdown)
- ✅ Include executable Python/bash scripts
- ✅ Use progressive disclosure (SKILL.md + reference files)
- ✅ Be testable in all Claude environments

### OpenSkills Enhancements (OPTIONAL)

Add WASM when justified:
- ✅ **Performance** - 10x+ speed improvement
- ✅ **IP Protection** - Hide proprietary algorithms
- ✅ **Scale** - Millions of invocations
- ✅ **Mobile** - Battery/performance critical
- ✅ **Recurring revenue** - Enhanced tier pricing

### Complete Knowledge Products

OpenSkills packages combine:
- **SKILL.md** - Claude-compatible instructions
- **scripts/** - Python/bash implementations (Claude)
- **skill.wasm** - Optimized implementation (OpenSkills)
- **reference/** - Deep-dive documentation
- **examples/** - Real-world use cases
- **CHANGELOG.md** - Version history and improvements

### Best Practices

**Development process:**
1. Start with Claude-only (Python/bash scripts)
2. Test in all Claude environments
3. Add comprehensive documentation
4. Consider WASM if performance/IP critical
5. Maintain Claude compatibility always

**Documentation strategy:**
- Explain methodology without revealing implementation
- Use progressive disclosure for complex skills
- Provide real-world examples
- Version strategically for upgrade revenue

**The balance:**
- **Scripts (Claude)**: Working implementation, visible code
- **WASM (OpenSkills)**: Optimized + IP-protected
- **Documentation**: Explains "what" and "why", not "how exactly"
- **Examples**: Enable customers to extract maximum value
- **Versioning**: Continuous improvement = recurring revenue

### Distribution

**One package, multiple runtimes:**

```
your-skill-v2.1.0.zip
├── SKILL.md                    # All runtimes read this
├── scripts/                    # Claude executes these
│   └── extract_text.py
├── reference/                  # All runtimes can access
│   └── methodology.md
├── skill.wasm                  # OpenSkills uses this (optional)
└── skill.json                  # OpenSkills metadata (optional)
```

**Customer experience:**

| Customer Uses | Gets |
|---------------|------|
| **Claude API** | Working skill (Python scripts) |
| **Claude Code** | Working skill (Python scripts) |
| **Claude.ai** | Working skill (Python scripts) |
| **OpenSkills** | Enhanced skill (WASM, 10x faster, IP protected) |

**Result:** Same zip file works everywhere. Claude customers get value. OpenSkills customers get MORE value.

Build skills that work in Claude today, enhance for OpenSkills tomorrow.
