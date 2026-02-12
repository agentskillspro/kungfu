<script setup lang="ts">
import { ref, watch } from 'vue'

interface SkillMetadata {
  name: string
  description: string
  version: string
  author?: string
  tags?: string[]
  command?: string
  timeout?: number
  runtime_type?: 'script' | 'wasm' | 'none'
  input_schema?: Record<string, unknown>
  output_schema?: Record<string, unknown>
}

const props = defineProps<{
  modelValue: SkillMetadata
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: SkillMetadata): void
}>()

const local = ref<SkillMetadata>({ ...props.modelValue })
const tagsInput = ref(props.modelValue.tags?.join(', ') || '')

// Parse input schema for display
const inputSchemaJson = ref(
  props.modelValue.input_schema
    ? JSON.stringify(props.modelValue.input_schema, null, 2)
    : '{\n  "type": "object",\n  "properties": {}\n}'
)
const outputSchemaJson = ref(
  props.modelValue.output_schema
    ? JSON.stringify(props.modelValue.output_schema, null, 2)
    : '{\n  "type": "object",\n  "properties": {}\n}'
)

const inputSchemaError = ref<string | null>(null)
const outputSchemaError = ref<string | null>(null)

// Watch for external changes
watch(() => props.modelValue, (newVal) => {
  local.value = { ...newVal }
  tagsInput.value = newVal.tags?.join(', ') || ''
  if (newVal.input_schema) {
    inputSchemaJson.value = JSON.stringify(newVal.input_schema, null, 2)
  }
  if (newVal.output_schema) {
    outputSchemaJson.value = JSON.stringify(newVal.output_schema, null, 2)
  }
}, { deep: true })

function updateField<K extends keyof SkillMetadata>(field: K, value: SkillMetadata[K]) {
  local.value[field] = value
  emitUpdate()
}

function updateTags() {
  const tags = tagsInput.value
    .split(',')
    .map(t => t.trim())
    .filter(t => t.length > 0)
  local.value.tags = tags
  emitUpdate()
}

function updateInputSchema() {
  inputSchemaError.value = null
  try {
    const parsed = JSON.parse(inputSchemaJson.value)
    local.value.input_schema = parsed
    emitUpdate()
  } catch (e) {
    inputSchemaError.value = 'Invalid JSON'
  }
}

function updateOutputSchema() {
  outputSchemaError.value = null
  try {
    const parsed = JSON.parse(outputSchemaJson.value)
    local.value.output_schema = parsed
    emitUpdate()
  } catch (e) {
    outputSchemaError.value = 'Invalid JSON'
  }
}

function emitUpdate() {
  emit('update:modelValue', { ...local.value })
}

const runtimeOptions = [
  { value: 'script', label: 'Script (Python/Bash)' },
  { value: 'wasm', label: 'WebAssembly' },
  { value: 'none', label: 'None (Prompt only)' },
]
</script>

<template>
  <div class="space-y-6">
    <!-- Basic Info -->
    <div class="card">
      <div class="card-header">Basic Information</div>
      <div class="card-body space-y-4">
        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Name</label>
          <input
            type="text"
            :value="local.name"
            @input="updateField('name', ($event.target as HTMLInputElement).value)"
            class="input"
            placeholder="my-skill"
          />
          <p class="mt-1 text-xs" style="color: var(--text-muted);">Unique identifier for the skill (lowercase, hyphens only)</p>
        </div>

        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Description</label>
          <textarea
            :value="local.description"
            @input="updateField('description', ($event.target as HTMLTextAreaElement).value)"
            class="input"
            rows="3"
            placeholder="A brief description of what this skill does"
          />
        </div>

        <div class="grid grid-cols-2 gap-4">
          <div>
            <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Version</label>
            <input
              type="text"
              :value="local.version"
              @input="updateField('version', ($event.target as HTMLInputElement).value)"
              class="input"
              placeholder="1.0.0"
            />
          </div>
          <div>
            <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Author</label>
            <input
              type="text"
              :value="local.author || ''"
              @input="updateField('author', ($event.target as HTMLInputElement).value)"
              class="input"
              placeholder="Your Name"
            />
          </div>
        </div>

        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Tags</label>
          <input
            type="text"
            v-model="tagsInput"
            @blur="updateTags"
            class="input"
            placeholder="tag1, tag2, tag3"
          />
          <p class="mt-1 text-xs" style="color: var(--text-muted);">Comma-separated list of tags</p>
        </div>
      </div>
    </div>

    <!-- Execution Config -->
    <div class="card">
      <div class="card-header">Execution Configuration</div>
      <div class="card-body space-y-4">
        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Runtime Type</label>
          <select
            :value="local.runtime_type || 'script'"
            @change="updateField('runtime_type', ($event.target as HTMLSelectElement).value as 'script' | 'wasm' | 'none')"
            class="input"
          >
            <option v-for="opt in runtimeOptions" :key="opt.value" :value="opt.value">
              {{ opt.label }}
            </option>
          </select>
        </div>

        <div v-if="local.runtime_type === 'script'">
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Command</label>
          <input
            type="text"
            :value="local.command || ''"
            @input="updateField('command', ($event.target as HTMLInputElement).value)"
            class="input font-mono text-sm"
            placeholder="python main.py"
          />
          <p class="mt-1 text-xs" style="color: var(--text-muted);">The command to execute the skill</p>
        </div>

        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Timeout (seconds)</label>
          <input
            type="number"
            :value="local.timeout || 30"
            @input="updateField('timeout', parseInt(($event.target as HTMLInputElement).value) || 30)"
            class="input"
            min="1"
            max="300"
          />
        </div>
      </div>
    </div>

    <!-- Input Schema -->
    <div class="card">
      <div class="card-header">Input Schema (JSON Schema)</div>
      <div class="card-body">
        <textarea
          v-model="inputSchemaJson"
          @blur="updateInputSchema"
          class="input font-mono text-sm"
          rows="8"
          spellcheck="false"
        />
        <p v-if="inputSchemaError" class="mt-1 text-sm" style="color: #ef4444;">{{ inputSchemaError }}</p>
        <p class="mt-1 text-xs" style="color: var(--text-muted);">
          Define the expected input structure using JSON Schema format
        </p>
      </div>
    </div>

    <!-- Output Schema -->
    <div class="card">
      <div class="card-header">Output Schema (JSON Schema)</div>
      <div class="card-body">
        <textarea
          v-model="outputSchemaJson"
          @blur="updateOutputSchema"
          class="input font-mono text-sm"
          rows="8"
          spellcheck="false"
        />
        <p v-if="outputSchemaError" class="mt-1 text-sm" style="color: #ef4444;">{{ outputSchemaError }}</p>
        <p class="mt-1 text-xs" style="color: var(--text-muted);">
          Define the expected output structure using JSON Schema format
        </p>
      </div>
    </div>
  </div>
</template>
