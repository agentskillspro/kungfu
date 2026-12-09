// Read and write the YAML frontmatter of a SKILL.md, keeping every key the
// editor doesn't manage and the Markdown body untouched.
import { parse, stringify } from 'yaml'

export interface EditableMetadata {
  name: string
  description: string
  version: string
  author?: string
  tags?: string[]
  input_schema?: Record<string, unknown>
  output_schema?: Record<string, unknown>
}

const FRONTMATTER = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?([\s\S]*)$/

export function splitFrontmatter(text: string): { data: Record<string, unknown>; body: string } {
  const match = text.match(FRONTMATTER)
  if (!match) return { data: {}, body: text }
  const data = parse(match[1] ?? '')
  return {
    data: data && typeof data === 'object' && !Array.isArray(data) ? (data as Record<string, unknown>) : {},
    body: match[2] ?? '',
  }
}

export function readMetadata(text: string): EditableMetadata {
  const { data } = splitFrontmatter(text)
  const meta = (data.metadata ?? {}) as Record<string, unknown>
  const str = (v: unknown) => (typeof v === 'string' || typeof v === 'number' ? String(v) : '')
  const tags = str(meta.tags)
  return {
    name: str(data.name),
    description: str(data.description),
    version: str(data.version) || str(meta.version),
    author: str(meta.author),
    tags: tags ? tags.split(',').map((t) => t.trim()).filter(Boolean) : [],
    input_schema: (data.input_schema as Record<string, unknown>) ?? {},
    output_schema: (data.output_schema as Record<string, unknown>) ?? {},
  }
}

const isEmpty = (o: unknown) => !o || (typeof o === 'object' && Object.keys(o as object).length === 0)

/** Return `text` with the managed metadata fields replaced. */
export function writeMetadata(text: string, m: EditableMetadata): string {
  const { data, body } = splitFrontmatter(text)
  const set = (obj: Record<string, unknown>, key: string, value: unknown) => {
    if (value === undefined || value === '' || isEmpty(value)) delete obj[key]
    else obj[key] = value
  }
  set(data, 'name', m.name)
  set(data, 'description', m.description)
  set(data, 'version', m.version)
  set(data, 'input_schema', m.input_schema)
  set(data, 'output_schema', m.output_schema)

  // Agent Skills keep extra fields in a string-to-string `metadata` map
  const meta = { ...((data.metadata as Record<string, unknown>) ?? {}) }
  set(meta, 'author', m.author)
  set(meta, 'tags', m.tags?.length ? m.tags.join(', ') : '')
  if (data.version !== undefined) delete meta.version // top-level wins
  set(data, 'metadata', meta)

  return `---\n${stringify(data, { lineWidth: 0 })}---\n${body}`
}
