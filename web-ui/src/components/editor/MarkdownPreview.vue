<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{
  content: string
}>()

// Parse YAML frontmatter
const parsed = computed(() => {
  const content = props.content || ''
  const frontmatterMatch = content.match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/)

  if (frontmatterMatch && frontmatterMatch[1] && frontmatterMatch[2]) {
    const yamlContent = frontmatterMatch[1]
    const markdown = frontmatterMatch[2]

    // Simple YAML parsing (for display purposes)
    const metadata: Record<string, unknown> = {}
    const lines = yamlContent.split('\n')
    let currentKey = ''
    let inArray = false
    let arrayItems: string[] = []

    for (const line of lines) {
      if (line.startsWith('  - ') && inArray) {
        arrayItems.push(line.substring(4).trim())
      } else if (line.includes(':')) {
        if (inArray && currentKey) {
          metadata[currentKey] = arrayItems
          arrayItems = []
          inArray = false
        }

        const colonIndex = line.indexOf(':')
        const key = line.substring(0, colonIndex).trim()
        const value = line.substring(colonIndex + 1).trim()

        if (value === '') {
          currentKey = key
          inArray = true
        } else {
          metadata[key] = value
        }
      }
    }

    if (inArray && currentKey) {
      metadata[currentKey] = arrayItems
    }

    return { metadata, markdown, hasValidFrontmatter: true }
  }

  return { metadata: {}, markdown: content, hasValidFrontmatter: false }
})

// Simple markdown to HTML conversion (basic implementation)
const renderedMarkdown = computed(() => {
  let md: string = parsed.value.markdown || ''

  // Headers
  md = md.replace(/^### (.*$)/gim, '<h3 class="text-lg font-semibold mt-4 mb-2" style="color: var(--text-primary);">$1</h3>')
  md = md.replace(/^## (.*$)/gim, '<h2 class="text-xl font-semibold mt-6 mb-3" style="color: var(--text-primary);">$1</h2>')
  md = md.replace(/^# (.*$)/gim, '<h1 class="text-2xl font-bold mt-6 mb-4" style="color: var(--text-primary);">$1</h1>')

  // Bold and italic
  md = md.replace(/\*\*\*(.*?)\*\*\*/g, '<strong><em>$1</em></strong>')
  md = md.replace(/\*\*(.*?)\*\*/g, '<strong>$1</strong>')
  md = md.replace(/\*(.*?)\*/g, '<em>$1</em>')

  // Code blocks
  md = md.replace(/```(\w*)\n([\s\S]*?)```/g, (_match: string, _lang: string, code: string) => {
    return `<pre class="p-4 rounded-lg overflow-auto my-4" style="background-color: var(--bg-tertiary);"><code class="text-sm font-mono" style="color: var(--text-primary);">${escapeHtml(code.trim())}</code></pre>`
  })

  // Inline code
  md = md.replace(/`([^`]+)`/g, '<code class="px-1.5 py-0.5 rounded text-sm font-mono" style="background-color: var(--bg-tertiary); color: var(--accent-primary);">$1</code>')

  // Lists
  md = md.replace(/^\s*[-*]\s+(.*$)/gim, '<li class="ml-4" style="color: var(--text-secondary);">$1</li>')
  md = md.replace(/(<li.*<\/li>)\n(<li)/g, '$1$2')
  md = md.replace(/(<li.*<\/li>)/g, '<ul class="list-disc my-2">$1</ul>')

  // Links
  md = md.replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2" class="underline" style="color: var(--accent-primary);" target="_blank" rel="noopener">$1</a>')

  // Paragraphs
  md = md.replace(/\n\n/g, '</p><p class="my-3" style="color: var(--text-secondary);">')
  md = `<p class="my-3" style="color: var(--text-secondary);">${md}</p>`

  // Clean up empty paragraphs
  md = md.replace(/<p[^>]*>\s*<\/p>/g, '')

  return md
})

function escapeHtml(text: string): string {
  const map: Record<string, string> = {
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    '"': '&quot;',
    "'": '&#039;'
  }
  return text.replace(/[&<>"']/g, m => map[m] || m)
}
</script>

<template>
  <div class="preview-container">
    <!-- Frontmatter Status -->
    <div
      class="mb-4 px-3 py-2 rounded-lg flex items-center gap-2 text-sm"
      :style="{
        backgroundColor: parsed.hasValidFrontmatter ? 'rgba(34, 197, 94, 0.1)' : 'rgba(234, 179, 8, 0.1)',
        color: parsed.hasValidFrontmatter ? '#22c55e' : '#eab308',
      }"
    >
      <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path
          v-if="parsed.hasValidFrontmatter"
          stroke-linecap="round"
          stroke-linejoin="round"
          stroke-width="2"
          d="M5 13l4 4L19 7"
        />
        <path
          v-else
          stroke-linecap="round"
          stroke-linejoin="round"
          stroke-width="2"
          d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"
        />
      </svg>
      <span>{{ parsed.hasValidFrontmatter ? 'Valid YAML frontmatter detected' : 'No YAML frontmatter found' }}</span>
    </div>

    <!-- Parsed Metadata -->
    <div v-if="parsed.hasValidFrontmatter && Object.keys(parsed.metadata).length > 0" class="card mb-6">
      <div class="card-header">Skill Metadata</div>
      <div class="card-body">
        <dl class="grid grid-cols-2 gap-4">
          <div v-for="(value, key) in parsed.metadata" :key="key as string">
            <dt class="text-xs font-medium uppercase tracking-wider" style="color: var(--text-muted);">
              {{ key }}
            </dt>
            <dd class="mt-1 text-sm" style="color: var(--text-primary);">
              <template v-if="Array.isArray(value)">
                <span
                  v-for="(item, i) in value"
                  :key="i"
                  class="inline-block mr-1 mb-1 px-2 py-0.5 rounded text-xs"
                  style="background-color: var(--bg-tertiary);"
                >
                  {{ item }}
                </span>
              </template>
              <template v-else>
                {{ value }}
              </template>
            </dd>
          </div>
        </dl>
      </div>
    </div>

    <!-- Rendered Markdown -->
    <div class="card">
      <div class="card-header">Content Preview</div>
      <div class="card-body prose max-w-none" v-html="renderedMarkdown" />
    </div>
  </div>
</template>

<style scoped>
.prose :deep(ul) {
  list-style-type: disc;
  padding-left: 1.5rem;
}

.prose :deep(ol) {
  list-style-type: decimal;
  padding-left: 1.5rem;
}

.prose :deep(li) {
  margin-top: 0.25rem;
  margin-bottom: 0.25rem;
}
</style>
