<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useSkills } from '../composables/useSkills'
import type { SkillFile, ExecutionConfig } from '../types/skill'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import BaseModal from '../components/common/BaseModal.vue'

const router = useRouter()
const { createSkill, loading, error } = useSkills()

// Tabs
type Tab = 'metadata' | 'scripts' | 'schema' | 'preview'
const activeTab = ref<Tab>('metadata')

// Form state
const form = ref({
  name: '',
  description: '',
  instructions: '# Skill Instructions\n\nDescribe what this skill does and how to use it.\n\n## Usage\n\nProvide usage examples here.',
})

// Scripts state
const scripts = ref<SkillFile[]>([])
const newScriptModal = ref(false)
const newScript = ref({ name: '', language: 'python' as 'python' | 'bash' })
const activeScriptIndex = ref<number | null>(null)

// Schema state
const inputSchema = ref({
  type: 'object',
  properties: {} as Record<string, { type: string; description?: string }>,
  required: [] as string[],
})
const newPropertyModal = ref(false)
const newProperty = ref({ name: '', type: 'string', description: '', required: false })

// Execution config
const hasExecution = ref(false)
const execution = ref<ExecutionConfig>({
  type: 'process',
  command: ['python3', 'scripts/main.py'],
  timeout_ms: 30000,
})

// Validation
const validationErrors = ref<Record<string, string>>({})

function validateName(name: string): string | null {
  if (!name) return 'Name is required'
  if (name.length > 64) return 'Name must be 64 characters or less'
  if (!/^[a-z][a-z0-9-]*$/.test(name)) return 'Use lowercase letters, numbers, and hyphens only (start with letter)'
  if (name.endsWith('-')) return 'Cannot end with hyphen'
  if (name.includes('--')) return 'Cannot contain consecutive hyphens'
  return null
}

function validateForm(): boolean {
  validationErrors.value = {}

  const nameError = validateName(form.value.name)
  if (nameError) validationErrors.value.name = nameError

  if (!form.value.description) {
    validationErrors.value.description = 'Description is required'
  }

  return Object.keys(validationErrors.value).length === 0
}

// Script management
function addScript() {
  if (!newScript.value.name) return

  const ext = newScript.value.language === 'python' ? '.py' : '.sh'
  const filename = newScript.value.name.endsWith(ext) ? newScript.value.name : newScript.value.name + ext
  const path = `scripts/${filename}`

  // Check for duplicate
  if (scripts.value.some(s => s.path === path)) {
    return
  }

  const template = newScript.value.language === 'python'
    ? `#!/usr/bin/env python3
"""${form.value.name || 'Skill'} - ${newScript.value.name}"""

import json
import sys

def main():
    # Read input from stdin
    input_data = sys.stdin.read()
    if input_data:
        args = json.loads(input_data)
    else:
        args = {}

    # Your skill logic here
    result = {
        "message": "Hello from ${newScript.value.name}!",
        "input": args
    }

    # Output result as JSON
    print(json.dumps(result))

if __name__ == "__main__":
    main()
`
    : `#!/bin/bash
# ${form.value.name || 'Skill'} - ${newScript.value.name}

# Read input from stdin
INPUT=$(cat)

# Your skill logic here
echo "{\\"message\\": \\"Hello from ${newScript.value.name}!\\"}"
`

  scripts.value.push({ path, content: template })
  activeScriptIndex.value = scripts.value.length - 1
  newScriptModal.value = false
  newScript.value = { name: '', language: 'python' }

  // Auto-set execution command if this is the first script
  if (scripts.value.length === 1) {
    hasExecution.value = true
    execution.value.command = newScript.value.language === 'python'
      ? ['python3', path]
      : ['bash', path]
  }
}

function removeScript(index: number) {
  scripts.value.splice(index, 1)
  if (activeScriptIndex.value === index) {
    activeScriptIndex.value = scripts.value.length > 0 ? 0 : null
  } else if (activeScriptIndex.value !== null && activeScriptIndex.value > index) {
    activeScriptIndex.value--
  }
}

// Schema management
function addProperty() {
  if (!newProperty.value.name) return

  inputSchema.value.properties[newProperty.value.name] = {
    type: newProperty.value.type,
    ...(newProperty.value.description && { description: newProperty.value.description }),
  }

  if (newProperty.value.required) {
    inputSchema.value.required.push(newProperty.value.name)
  }

  newPropertyModal.value = false
  newProperty.value = { name: '', type: 'string', description: '', required: false }
}

function removeProperty(name: string) {
  delete inputSchema.value.properties[name]
  inputSchema.value.required = inputSchema.value.required.filter(r => r !== name)
}

// Preview generation
const generatedSkillMd = computed(() => {
  let content = '---\n'
  content += `name: ${form.value.name || 'my-skill'}\n`
  content += `description: ${form.value.description || 'A new skill'}\n`

  if (Object.keys(inputSchema.value.properties).length > 0) {
    content += 'input_schema:\n'
    content += `  type: object\n`
    content += `  properties:\n`
    for (const [name, prop] of Object.entries(inputSchema.value.properties)) {
      content += `    ${name}:\n`
      content += `      type: ${prop.type}\n`
      if (prop.description) {
        content += `      description: ${prop.description}\n`
      }
    }
    if (inputSchema.value.required.length > 0) {
      content += `  required: [${inputSchema.value.required.join(', ')}]\n`
    }
  }

  content += '---\n\n'
  content += form.value.instructions

  return content
})

// Submit
async function handleSubmit() {
  if (!validateForm()) {
    activeTab.value = 'metadata'
    return
  }

  const payload = {
    name: form.value.name,
    description: form.value.description,
    instructions: form.value.instructions,
    input_schema: Object.keys(inputSchema.value.properties).length > 0 ? inputSchema.value : undefined,
    files: scripts.value,
    execution: hasExecution.value ? {
      type: execution.value.type,
      command: execution.value.command,
      timeout_ms: execution.value.timeout_ms,
    } : undefined,
  }

  const success = await createSkill(payload)

  if (success) {
    router.push(`/skills/${form.value.name}`)
  }
}

// Watch for script changes to auto-update execution command
watch(() => scripts.value.length, (len) => {
  if (len > 0 && !hasExecution.value) {
    const firstScript = scripts.value[0]
    if (firstScript) {
      hasExecution.value = true
      if (firstScript.path.endsWith('.py')) {
        execution.value.command = ['python3', firstScript.path]
      } else {
        execution.value.command = ['bash', firstScript.path]
      }
    }
  }
})
</script>

<template>
  <div>
    <!-- Breadcrumb -->
    <nav class="mb-4">
      <ol class="flex items-center space-x-2 text-sm" style="color: var(--text-muted);">
        <li>
          <router-link to="/" class="hover:underline">Skills</router-link>
        </li>
        <li>
          <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 20 20">
            <path fill-rule="evenodd" d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z" clip-rule="evenodd" />
          </svg>
        </li>
        <li class="font-medium" style="color: var(--text-primary);">Create Skill</li>
      </ol>
    </nav>

    <div class="flex justify-between items-center mb-6">
      <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Create New Skill</h1>
      <div class="flex space-x-3">
        <router-link to="/" class="btn btn-secondary">Cancel</router-link>
        <button class="btn btn-primary" :disabled="loading" @click="handleSubmit">
          <LoadingSpinner v-if="loading" size="sm" class="mr-2" />
          Create Skill
        </button>
      </div>
    </div>

    <!-- Error banner -->
    <div v-if="error" class="mb-4 rounded-lg p-4" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.2);">
      <p class="text-sm" style="color: #ef4444;">{{ error }}</p>
    </div>

    <!-- Tabs -->
    <div class="mb-6" style="border-bottom: 1px solid var(--border-color);">
      <nav class="-mb-px flex space-x-8">
        <button
          v-for="tab in (['metadata', 'scripts', 'schema', 'preview'] as Tab[])"
          :key="tab"
          class="py-4 px-1 font-medium text-sm capitalize transition-colors"
          :style="activeTab === tab
            ? 'border-bottom: 2px solid var(--accent-primary); color: var(--accent-primary);'
            : 'border-bottom: 2px solid transparent; color: var(--text-muted);'"
          @click="activeTab = tab"
        >
          {{ tab }}
          <span v-if="tab === 'scripts' && scripts.length > 0" class="ml-2 px-2 py-0.5 rounded-full text-xs" style="background-color: var(--bg-tertiary); color: var(--text-muted);">
            {{ scripts.length }}
          </span>
          <span v-if="tab === 'schema' && Object.keys(inputSchema.properties).length > 0" class="ml-2 px-2 py-0.5 rounded-full text-xs" style="background-color: var(--bg-tertiary); color: var(--text-muted);">
            {{ Object.keys(inputSchema.properties).length }}
          </span>
        </button>
      </nav>
    </div>

    <!-- Tab Content -->
    <div class="max-w-4xl">
      <!-- Metadata Tab -->
      <div v-show="activeTab === 'metadata'" class="space-y-6">
        <!-- Name -->
        <div>
          <label for="name" class="block text-sm font-medium" style="color: var(--text-secondary);">Skill Name *</label>
          <input
            id="name"
            v-model="form.name"
            type="text"
            class="mt-1 input"
            :style="validationErrors.name ? 'border-color: #ef4444;' : ''"
            placeholder="my-awesome-skill"
          />
          <p v-if="validationErrors.name" class="mt-1 text-sm" style="color: #ef4444;">{{ validationErrors.name }}</p>
          <p v-else class="mt-1 text-xs" style="color: var(--text-muted);">Lowercase letters, numbers, and hyphens only. Must start with a letter.</p>
        </div>

        <!-- Description -->
        <div>
          <label for="description" class="block text-sm font-medium" style="color: var(--text-secondary);">Description *</label>
          <textarea
            id="description"
            v-model="form.description"
            rows="2"
            class="mt-1 input"
            :style="validationErrors.description ? 'border-color: #ef4444;' : ''"
            placeholder="A brief description of what this skill does"
          />
          <p v-if="validationErrors.description" class="mt-1 text-sm" style="color: #ef4444;">{{ validationErrors.description }}</p>
        </div>

        <!-- Instructions -->
        <div>
          <label for="instructions" class="block text-sm font-medium" style="color: var(--text-secondary);">Instructions (Markdown)</label>
          <textarea
            id="instructions"
            v-model="form.instructions"
            rows="12"
            class="mt-1 input font-mono text-sm"
            placeholder="# Instructions"
          />
          <p class="mt-1 text-xs" style="color: var(--text-muted);">Markdown content describing how to use this skill. This becomes the body of SKILL.md</p>
        </div>

        <!-- Execution Config -->
        <div class="pt-6" style="border-top: 1px solid var(--border-color);">
          <div class="flex items-center justify-between">
            <div>
              <h3 class="text-sm font-medium" style="color: var(--text-primary);">Execution Configuration</h3>
              <p class="text-xs" style="color: var(--text-muted);">Configure how this skill should be executed</p>
            </div>
            <label class="flex items-center cursor-pointer">
              <input type="checkbox" v-model="hasExecution" class="rounded">
              <span class="ml-2 text-sm" style="color: var(--text-secondary);">Enable execution</span>
            </label>
          </div>

          <div v-if="hasExecution" class="mt-4 space-y-4 pl-4" style="border-left: 2px solid var(--border-color);">
            <div>
              <label class="block text-sm font-medium" style="color: var(--text-secondary);">Command</label>
              <input
                type="text"
                class="mt-1 input font-mono text-sm"
                placeholder="python3 scripts/main.py"
                :value="execution.command.join(' ')"
                @input="execution.command = ($event.target as HTMLInputElement).value.split(' ')"
              />
              <p class="mt-1 text-xs" style="color: var(--text-muted);">Command to execute (space-separated)</p>
            </div>

            <div>
              <label class="block text-sm font-medium" style="color: var(--text-secondary);">Timeout (ms)</label>
              <input
                v-model.number="execution.timeout_ms"
                type="number"
                min="1000"
                max="300000"
                class="mt-1 input w-32"
              />
            </div>
          </div>
        </div>
      </div>

      <!-- Scripts Tab -->
      <div v-show="activeTab === 'scripts'">
        <div class="flex justify-between items-center mb-4">
          <p class="text-sm" style="color: var(--text-muted);">Add Python or Bash scripts that will be executed by this skill.</p>
          <button class="btn btn-primary btn-sm" @click="newScriptModal = true">
            <svg class="w-4 h-4 mr-1" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
            </svg>
            Add Script
          </button>
        </div>

        <div v-if="scripts.length === 0" class="text-center py-12 rounded-lg" style="background-color: var(--bg-tertiary); border: 2px dashed var(--border-color);">
          <svg class="mx-auto h-12 w-12" style="color: var(--text-muted);" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
          </svg>
          <h3 class="mt-2 text-sm font-medium" style="color: var(--text-primary);">No scripts yet</h3>
          <p class="mt-1 text-sm" style="color: var(--text-muted);">Add a Python or Bash script to make this skill executable.</p>
          <button class="mt-4 btn btn-primary btn-sm" @click="newScriptModal = true">Add Script</button>
        </div>

        <div v-else class="grid grid-cols-4 gap-4">
          <!-- Script list -->
          <div class="col-span-1 space-y-2">
            <div
              v-for="(script, index) in scripts"
              :key="script.path"
              class="p-3 rounded-lg cursor-pointer flex justify-between items-center group transition-colors"
              :style="activeScriptIndex === index
                ? 'background-color: rgba(59, 130, 246, 0.1); border: 1px solid rgba(59, 130, 246, 0.3);'
                : 'background-color: var(--bg-tertiary); border: 1px solid transparent;'"
              @click="activeScriptIndex = index"
            >
              <div class="flex items-center min-w-0">
                <svg class="h-5 w-5 mr-2 flex-shrink-0" style="color: var(--text-muted);" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
                </svg>
                <span class="text-sm font-mono truncate" style="color: var(--text-primary);">{{ script.path.split('/').pop() }}</span>
              </div>
              <button
                class="opacity-0 group-hover:opacity-100 transition-opacity p-1"
                style="color: var(--text-muted);"
                @click.stop="removeScript(index)"
                @mouseenter="($event.target as HTMLElement).style.color = '#ef4444'"
                @mouseleave="($event.target as HTMLElement).style.color = 'var(--text-muted)'"
              >
                <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
                </svg>
              </button>
            </div>
          </div>

          <!-- Script editor -->
          <div class="col-span-3">
            <div v-if="activeScriptIndex !== null && scripts[activeScriptIndex]" class="card">
              <div class="card-header flex justify-between items-center">
                <span class="font-mono text-sm">{{ scripts[activeScriptIndex]?.path }}</span>
              </div>
              <div class="p-0">
                <textarea
                  v-model="scripts[activeScriptIndex]!.content"
                  class="w-full h-96 p-4 font-mono text-sm border-0 focus:ring-0 resize-none"
                  style="background-color: var(--bg-primary); color: var(--text-primary);"
                  spellcheck="false"
                />
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Schema Tab -->
      <div v-show="activeTab === 'schema'">
        <div class="flex justify-between items-center mb-4">
          <p class="text-sm" style="color: var(--text-muted);">Define the input parameters that this skill accepts.</p>
          <button class="btn btn-primary btn-sm" @click="newPropertyModal = true">
            <svg class="w-4 h-4 mr-1" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
            </svg>
            Add Property
          </button>
        </div>

        <div v-if="Object.keys(inputSchema.properties).length === 0" class="text-center py-12 rounded-lg" style="background-color: var(--bg-tertiary); border: 2px dashed var(--border-color);">
          <svg class="mx-auto h-12 w-12" style="color: var(--text-muted);" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2" />
          </svg>
          <h3 class="mt-2 text-sm font-medium" style="color: var(--text-primary);">No input schema</h3>
          <p class="mt-1 text-sm" style="color: var(--text-muted);">Define input parameters to validate arguments passed to this skill.</p>
        </div>

        <div v-else class="space-y-2">
          <div
            v-for="(prop, name) in inputSchema.properties"
            :key="name"
            class="flex items-center justify-between p-4 rounded-lg"
            style="background-color: var(--bg-tertiary);"
          >
            <div class="flex items-center space-x-4">
              <div>
                <span class="font-mono font-medium" style="color: var(--text-primary);">{{ name }}</span>
                <span v-if="inputSchema.required.includes(name as string)" class="ml-2 text-xs" style="color: #ef4444;">required</span>
              </div>
              <span class="badge badge-blue">{{ prop.type }}</span>
              <span v-if="prop.description" class="text-sm" style="color: var(--text-muted);">{{ prop.description }}</span>
            </div>
            <button
              style="color: var(--text-muted);"
              @click="removeProperty(name as string)"
              @mouseenter="($event.target as HTMLElement).style.color = '#ef4444'"
              @mouseleave="($event.target as HTMLElement).style.color = 'var(--text-muted)'"
            >
              <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
              </svg>
            </button>
          </div>
        </div>
      </div>

      <!-- Preview Tab -->
      <div v-show="activeTab === 'preview'">
        <div class="mb-4">
          <p class="text-sm" style="color: var(--text-muted);">Preview of the generated SKILL.md file.</p>
        </div>

        <div class="grid grid-cols-2 gap-6">
          <!-- Raw preview -->
          <div class="card">
            <div class="card-header">SKILL.md (Raw)</div>
            <div class="p-0">
              <pre class="p-4 text-sm font-mono whitespace-pre-wrap overflow-auto max-h-[500px]" style="background-color: var(--bg-tertiary); color: var(--text-primary);">{{ generatedSkillMd }}</pre>
            </div>
          </div>

          <!-- Files summary -->
          <div class="space-y-4">
            <div class="card">
              <div class="card-header">Files to Create</div>
              <div class="card-body">
                <ul class="space-y-2">
                  <li class="flex items-center text-sm" style="color: var(--text-primary);">
                    <svg class="h-4 w-4 mr-2" style="color: #22c55e;" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
                    </svg>
                    <span class="font-mono">SKILL.md</span>
                  </li>
                  <li v-if="hasExecution" class="flex items-center text-sm" style="color: var(--text-primary);">
                    <svg class="h-4 w-4 mr-2" style="color: #22c55e;" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
                    </svg>
                    <span class="font-mono">skill.json</span>
                  </li>
                  <li v-for="script in scripts" :key="script.path" class="flex items-center text-sm" style="color: var(--text-primary);">
                    <svg class="h-4 w-4 mr-2" style="color: #22c55e;" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
                    </svg>
                    <span class="font-mono">{{ script.path }}</span>
                  </li>
                </ul>
              </div>
            </div>

            <div v-if="hasExecution" class="card">
              <div class="card-header">Execution</div>
              <div class="card-body">
                <p class="text-sm" style="color: var(--text-primary);"><span class="font-medium">Command:</span> <code>{{ execution.command.join(' ') }}</code></p>
                <p class="text-sm mt-2" style="color: var(--text-primary);"><span class="font-medium">Timeout:</span> {{ execution.timeout_ms }}ms</p>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- New Script Modal -->
    <BaseModal :open="newScriptModal" title="Add New Script" @close="newScriptModal = false">
      <div class="space-y-4">
        <div>
          <label class="block text-sm font-medium" style="color: var(--text-secondary);">Script Name</label>
          <input
            v-model="newScript.name"
            type="text"
            class="mt-1 input"
            placeholder="main"
          />
          <p class="mt-1 text-xs" style="color: var(--text-muted);">Extension will be added automatically based on language</p>
        </div>
        <div>
          <label class="block text-sm font-medium" style="color: var(--text-secondary);">Language</label>
          <select v-model="newScript.language" class="mt-1 input">
            <option value="python">Python</option>
            <option value="bash">Bash</option>
          </select>
        </div>
      </div>
      <template #footer>
        <div class="flex justify-end space-x-3">
          <button class="btn btn-secondary" @click="newScriptModal = false">Cancel</button>
          <button class="btn btn-primary" :disabled="!newScript.name" @click="addScript">Add Script</button>
        </div>
      </template>
    </BaseModal>

    <!-- New Property Modal -->
    <BaseModal :open="newPropertyModal" title="Add Input Property" @close="newPropertyModal = false">
      <div class="space-y-4">
        <div>
          <label class="block text-sm font-medium" style="color: var(--text-secondary);">Property Name</label>
          <input
            v-model="newProperty.name"
            type="text"
            class="mt-1 input"
            placeholder="message"
          />
        </div>
        <div>
          <label class="block text-sm font-medium" style="color: var(--text-secondary);">Type</label>
          <select v-model="newProperty.type" class="mt-1 input">
            <option value="string">string</option>
            <option value="number">number</option>
            <option value="integer">integer</option>
            <option value="boolean">boolean</option>
            <option value="array">array</option>
            <option value="object">object</option>
          </select>
        </div>
        <div>
          <label class="block text-sm font-medium" style="color: var(--text-secondary);">Description (optional)</label>
          <input
            v-model="newProperty.description"
            type="text"
            class="mt-1 input"
            placeholder="What this property is for"
          />
        </div>
        <div class="flex items-center">
          <input
            id="required"
            v-model="newProperty.required"
            type="checkbox"
            class="rounded"
          />
          <label for="required" class="ml-2 text-sm" style="color: var(--text-secondary);">Required</label>
        </div>
      </div>
      <template #footer>
        <div class="flex justify-end space-x-3">
          <button class="btn btn-secondary" @click="newPropertyModal = false">Cancel</button>
          <button class="btn btn-primary" :disabled="!newProperty.name" @click="addProperty">Add Property</button>
        </div>
      </template>
    </BaseModal>
  </div>
</template>
