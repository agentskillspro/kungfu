# Skill Authoring Best Practices

The OpenSkills project mirrors Anthropic's Agent Skills system, so we follow the same authoring guidance published in the [Claude docs](https://docs.claude.com/en/docs/agents-and-tools/agent-skills/best-practices). This document distills the highlights for contributors creating reusable skill packages that can run on Claude, OpenAI, and other tool-call–capable runtimes.

## 1. Structure every skill the Claude way

```
my-skill/
├── SKILL.md          # YAML frontmatter + instruction body (Level 1 & 2)
├── reference/        # Optional markdown indexed directly from SKILL.md
├── scripts/          # Deterministic utilities Claude/OpenAI can invoke
└── assets/           # Static resources (templates, schemas, examples)
```

- **Frontmatter is mandatory**: `name` (lowercase, <=64 chars, hyphen-separated, no reserved words) and `description` (<=1024 chars, third-person, "what + when").
- **Progressive disclosure**: keep SKILL.md under ~500 lines and link out to additional files so the model loads instructions only when needed.
- **Shallow references**: link resources directly from SKILL.md (one hop) to avoid partial reads.

## 2. Write concise, trigger-rich descriptions

Claude pre-loads only the metadata from every skill. Claude/OpenAI models choose a skill based on the description text, so:

- Mention both the capability and the situations when it applies: `"Analyze Excel spreadsheets, create pivot tables, and generate charts. Use when handling .xlsx files or tabular KPI docs."`
- Keep the voice consistent (third-person) to avoid confusing the router.
- Reuse keywords your users are likely to say so `tool_choice:"auto"` matches reliably.

## 3. Optimize instructions for context windows

- Assume the model already knows generic concepts—focus on domain rules, workflows, templates, and validation steps.
- Set the right **degree of freedom**: high-level heuristics for open-ended work, parameterized pseudocode for guided flows, exact commands for fragile operations.
- Break complex content into dedicated files (e.g., `forms.md`, `reference/finance.md`, `scripts/fill_form.py`).

## 4. Encode workflows + feedback loops

Anthropic recommends explicit checklists so the agent can mark progress:

````markdown
## PDF form filling workflow
```
- [ ] Step 1: Run analyze_form.py
- [ ] Step 2: Update fields.json
- [ ] Step 3: Validate with validate_fields.py
- [ ] Step 4: Fill form
- [ ] Step 5: Verify output
```
````

Pair every destructive action with validation steps (plan → validate → execute). Write utility scripts for validators so Claude/OpenAI can fix issues iteratively.

## 5. Bundle executable helpers

Skills shine when repetitive scripts live alongside instructions:

- Provide deterministic scripts (`scripts/*.py`, `.sh`, etc.) instead of expecting the model to re-implement logic.
- Document each script with usage examples and expected outputs/errors.
- Handle errors inside the script (no "just fail and ask me" punts); log actionable messages.
- Prefer Unix paths (`scripts/validate.py`) so commands run on any surface.

## 6. Call out runtime constraints

Different surfaces have different capabilities:

| Surface | Network | Package installs | Notes |
|---------|---------|------------------|-------|
| Claude API | None | None (preinstalled only) | Requires `skills-2025-10-02` + code execution headers |
| Claude Code | Same as host machine | Allowed but keep local | Discovers `.claude/skills/` |
| Claude.ai | Admin-configurable | npm/PyPI allowed | Custom skills uploaded per user |
| OpenSkills wrapper | Depends on host (LiteLLM, OpenAI, etc.) | Managed by Local Skills Service | Service mounts skill dirs + executes scripts |

Document any dependencies in SKILL.md so the Local Skills Service can preflight them.

## 7. Security hygiene

Treat skills like software installs:

- Audit bundled files for unexpected network calls, data exfil routes, or tool abuse.
- Warn users if a script contacts external systems (even if optional).
- Ship policy metadata (`skill.policy.visibility`, allow/deny tags) so the wrapper can enforce tenant rules.

## 8. Evaluation-first iteration loop

Anthropic encourages building evals before bloating instructions:

1. Collect representative tasks the base model struggles with.
2. Formalize them as evaluation specs (inputs + expected behavior).
3. Author the minimal skill content required to pass those evals.
4. Test across target models (Claude Haiku/Sonnet/Opus, GPT-4o-mini, etc.) and revise iteratively.
5. Observe real usage ("Claude B" executing the skill) and feed insights back into instruction updates (with "Claude A" assisting authoring).

## 9. Checklist before publishing

- [ ] Name/description satisfy validation rules and mention triggers.
- [ ] SKILL.md body < ~500 lines; extra detail lives in separate files.
- [ ] References are one hop away from SKILL.md with descriptive filenames.
- [ ] Workflows include validation / verification steps.
- [ ] Scripts document inputs, outputs, and handle errors gracefully.
- [ ] Dependencies + runtime constraints are documented.
- [ ] Security review completed (or risky behavior clearly tagged).
- [ ] Evals run across intended models/providers.

Following these guidelines keeps our OpenAI SDK wrapper aligned with Anthropic's expectations and ensures the Local Skills Service can faithfully emulate Claude's VM environment.
