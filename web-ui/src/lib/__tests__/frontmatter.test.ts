import { describe, expect, it } from 'vitest'
import { readMetadata, splitFrontmatter, writeMetadata } from '../frontmatter'

const SKILL = `---
name: contract-review
description: "Review contracts: flag risky clauses"
license: MIT
metadata:
  author: legal-team
  tags: legal, review
---

# Contract review

Body text.
`

describe('frontmatter', () => {
  it('reads the editable fields', () => {
    const m = readMetadata(SKILL)
    expect(m.name).toBe('contract-review')
    expect(m.description).toBe('Review contracts: flag risky clauses')
    expect(m.author).toBe('legal-team')
    expect(m.tags).toEqual(['legal', 'review'])
    expect(m.version).toBe('')
  })

  it('writes edits back, keeping other keys and the body', () => {
    const m = readMetadata(SKILL)
    const out = writeMetadata(SKILL, { ...m, version: '1.3.0', tags: ['legal'], description: 'New: text' })
    const { data, body } = splitFrontmatter(out)
    expect(data.version).toBe('1.3.0')
    expect(data.description).toBe('New: text')
    expect(data.license).toBe('MIT')
    expect((data.metadata as Record<string, string>).tags).toBe('legal')
    expect(body).toContain('# Contract review\n\nBody text.')
    expect(readMetadata(out).version).toBe('1.3.0')
  })

  it('adds frontmatter to a file without any', () => {
    const out = writeMetadata('# Just a body\n', { name: 'x', description: 'y', version: '' })
    expect(readMetadata(out)).toMatchObject({ name: 'x', description: 'y' })
    expect(out.endsWith('# Just a body\n')).toBe(true)
  })
})
