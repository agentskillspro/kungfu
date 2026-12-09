<script setup lang="ts">
import { ref, onMounted, computed, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSkills } from '../composables/useSkills'
import { skillsApi } from '../api/skills'
import type { SkillDetails } from '../types/skill'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import TabPanel from '../components/common/TabPanel.vue'
import CodeEditor from '../components/editor/CodeEditor.vue'
import MetadataEditor from '../components/editor/MetadataEditor.vue'
import ScriptManager from '../components/editor/ScriptManager.vue'
import MarkdownPreview from '../components/editor/MarkdownPreview.vue'
import { readMetadata, writeMetadata } from '../lib/frontmatter'

const route = useRoute()
const router = useRouter()
const { getSkillDetails, updateSkillContent } = useSkills()

const skillName = computed(() => route.params.name as string)
const skill = ref<SkillDetails | null>(null)
const loading = ref(true)
const saving = ref(false)
const error = ref<string | null>(null)
const successMessage = ref<string | null>(null)

// Edit state
const activeTab = ref('files')
const activeFile = ref('SKILL.md')
const fileContent = ref('')
const originalContent = ref('')
const hasChanges = computed(() => fileContent.value !== originalContent.value)

// Track all file contents for unsaved changes
const fileContents = ref<Record<string, string>>({})
const originalContents = ref<Record<string, string>>({})
// Files created in this session that haven't been saved to the server yet
const unsavedNewFiles = new Set<string>()

// Metadata state (parsed from SKILL.md frontmatter)
const metadata = ref({
  name: '',
  description: '',
  version: '',
  author: '',
  tags: [] as string[],
  runtime_type: 'none' as 'script' | 'wasm' | 'none',
  input_schema: {} as Record<string, unknown>,
  output_schema: {} as Record<string, unknown>,
})

const tabs = [
  { id: 'files', label: 'Files', icon: 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z' },
  { id: 'metadata', label: 'Metadata', icon: 'M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z' },
  { id: 'scripts', label: 'Scripts', icon: 'M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z' },
  { id: 'preview', label: 'Preview', icon: 'M15 12a3 3 0 11-6 0 3 3 0 016 0z' },
]

onMounted(async () => {
  loading.value = true
  skill.value = await getSkillDetails(skillName.value)
  loading.value = false

  if (!skill.value) {
    error.value = 'Skill not found'
    return
  }

  // Load initial file content
  await loadFile('SKILL.md')

  // Metadata comes from SKILL.md's frontmatter
  syncMetadataFromSkillMd()
})

// Metadata tab <-> SKILL.md frontmatter. Edits in the tab are written into
// SKILL.md (and saved with it); hand edits to SKILL.md are picked up when the
// tab is opened again.
let syncingMetadata = false
function syncMetadataFromSkillMd() {
  const text = fileContents.value['SKILL.md']
  if (text === undefined || !skill.value) return
  syncingMetadata = true
  metadata.value = {
    ...metadata.value,
    ...readMetadata(text),
    runtime_type: skill.value.runtime_type || 'none',
  }
  queueMicrotask(() => { syncingMetadata = false })
}

watch(activeTab, (tab) => {
  if (tab === 'metadata') syncMetadataFromSkillMd()
})

watch(metadata, (m) => {
  if (syncingMetadata) return
  const text = fileContents.value['SKILL.md']
  if (text === undefined) return
  const updated = writeMetadata(text, m)
  fileContents.value['SKILL.md'] = updated
  if (activeFile.value === 'SKILL.md') fileContent.value = updated
}, { deep: true })

async function loadFile(path: string) {
  if (!skill.value) return

  // Check if we have cached content
  if (fileContents.value[path] !== undefined) {
    fileContent.value = fileContents.value[path]
    originalContent.value = originalContents.value[path] || fileContents.value[path]
    activeFile.value = path
    return
  }

  try {
    const content = await skillsApi.getContent(skillName.value, path)
    fileContent.value = content
    originalContent.value = content
    fileContents.value[path] = content
    originalContents.value[path] = content
    activeFile.value = path
    error.value = null
  } catch (e) {
    error.value = `Failed to load ${path}`
  }
}

// Watch for editor content changes
watch(fileContent, (newContent) => {
  fileContents.value[activeFile.value] = newContent
})

async function saveFile() {
  if (!skill.value || !hasChanges.value) return

  saving.value = true
  error.value = null
  successMessage.value = null

  const success = await updateSkillContent(skillName.value, {
    path: activeFile.value,
    content: fileContent.value,
  })

  saving.value = false

  if (success) {
    unsavedNewFiles.delete(activeFile.value)
    originalContent.value = fileContent.value
    originalContents.value[activeFile.value] = fileContent.value
    successMessage.value = 'File saved successfully'
    setTimeout(() => { successMessage.value = null }, 3000)

    // Reload skill details
    skill.value = await getSkillDetails(skillName.value)
  }
}

async function saveAllFiles() {
  if (!skill.value) return

  saving.value = true
  error.value = null
  successMessage.value = null

  let allSuccess = true

  for (const [path, content] of Object.entries(fileContents.value)) {
    if (content !== originalContents.value[path]) {
      const success = await updateSkillContent(skillName.value, { path, content })
      if (success) {
        originalContents.value[path] = content
        unsavedNewFiles.delete(path)
      } else {
        allSuccess = false
      }
    }
  }

  saving.value = false

  if (allSuccess) {
    successMessage.value = 'All files saved successfully'
    setTimeout(() => { successMessage.value = null }, 3000)
    skill.value = await getSkillDetails(skillName.value)
  }
}

function getFileLanguage(path: string): string {
  const ext = path.split('.').pop()?.toLowerCase()
  const map: Record<string, string> = {
    'md': 'markdown',
    'json': 'json',
    'py': 'python',
    'sh': 'shell',
    'js': 'javascript',
    'ts': 'typescript',
    'yaml': 'yaml',
    'yml': 'yaml',
    'toml': 'toml',
    'bash': 'shell',
  }
  return map[ext || ''] || 'plaintext'
}

function handleCreateFile(name: string, template: string) {
  // Add new file to list (will be created on save)
  const templates: Record<string, string> = {
    python: `#!/usr/bin/env python3
"""
${name} - Script for ${skillName.value}
"""

import json
import sys

def main():
    # Read input from stdin
    input_data = json.load(sys.stdin)

    # Your logic here
    result = {"status": "ok", "data": input_data}

    # Output result
    print(json.dumps(result))

if __name__ == "__main__":
    main()
`,
    bash: `#!/bin/bash
# ${name} - Script for ${skillName.value}

# Read JSON input
INPUT=$(cat)

# Your logic here
echo '{"status": "ok"}'
`,
    json: `{
  "name": "${skillName.value}",
  "version": "1.0.0"
}
`,
    text: `# ${name}
`,
  }

  const content = templates[template] || ''
  fileContents.value[name] = content
  originalContents.value[name] = '' // Mark as new file
  unsavedNewFiles.add(name)
  fileContent.value = content
  activeFile.value = name

  // Add to files list
  if (skill.value) {
    skill.value.files = [...skill.value.files, { path: name, size: content.length, file_type: 'text' }]
  }
}

async function handleDeleteFile(path: string) {
  // Files that exist on the server are deleted there; a file created in this
  // session and never saved only exists here.
  if (!unsavedNewFiles.has(path)) {
    try {
      await skillsApi.deleteFile(skillName.value, path)
    } catch (e) {
      error.value = `Could not delete ${path}: ${e instanceof Error ? e.message : e}`
      return
    }
  }
  unsavedNewFiles.delete(path)
  delete fileContents.value[path]
  delete originalContents.value[path]

  if (skill.value) {
    skill.value.files = skill.value.files.filter(f => f.path !== path)
  }

  if (activeFile.value === path) {
    loadFile('SKILL.md')
  }
}

const hasAnyChanges = computed(() => {
  for (const [path, content] of Object.entries(fileContents.value)) {
    if (content !== originalContents.value[path]) {
      return true
    }
  }
  return false
})

// Get SKILL.md content for preview
const skillMdContent = computed(() => {
  return fileContents.value['SKILL.md'] || fileContent.value
})
</script>

<template>
  <div class="h-full flex flex-col">
    <!-- Breadcrumb -->
    <nav class="mb-4">
      <ol class="flex items-center space-x-2 text-sm" style="color: var(--text-muted);">
        <li>
          <router-link to="/skills" class="hover:underline">Skills</router-link>
        </li>
        <li>
          <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 20 20">
            <path fill-rule="evenodd" d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z" clip-rule="evenodd" />
          </svg>
        </li>
        <li>
          <router-link :to="`/skills/${skillName}`" class="hover:underline">{{ skillName }}</router-link>
        </li>
        <li>
          <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 20 20">
            <path fill-rule="evenodd" d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z" clip-rule="evenodd" />
          </svg>
        </li>
        <li class="font-medium" style="color: var(--text-primary);">Edit</li>
      </ol>
    </nav>

    <!-- Loading -->
    <div v-if="loading" class="py-12">
      <LoadingSpinner size="lg" />
    </div>

    <!-- Error (no skill) -->
    <div v-else-if="!skill" class="rounded-lg p-4" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.2);">
      <p class="text-sm" style="color: #ef4444;">{{ error || 'Skill not found' }}</p>
      <button class="mt-2 btn btn-secondary btn-sm" @click="router.push('/skills')">Back to Skills</button>
    </div>

    <!-- Content -->
    <div v-else class="flex-1 flex flex-col min-h-0">
      <!-- Header -->
      <div class="flex justify-between items-center mb-4">
        <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Edit {{ skill.name }}</h1>
        <div class="flex items-center space-x-3">
          <!-- Success message -->
          <span v-if="successMessage" class="text-sm" style="color: #22c55e;">{{ successMessage }}</span>
          <!-- Save indicator -->
          <span v-if="hasAnyChanges" class="text-sm" style="color: #eab308;">Unsaved changes</span>
          <router-link :to="`/skills/${skillName}`" class="btn btn-secondary">Cancel</router-link>
          <button
            class="btn btn-primary"
            :disabled="!hasAnyChanges || saving"
            @click="saveAllFiles"
          >
            <LoadingSpinner v-if="saving" size="sm" class="mr-2" />
            Save All
          </button>
        </div>
      </div>

      <!-- Error banner -->
      <div v-if="error" class="mb-4 rounded-lg p-4" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.2);">
        <p class="text-sm" style="color: #ef4444;">{{ error }}</p>
      </div>

      <!-- Tabbed Interface -->
      <TabPanel v-model="activeTab" :tabs="tabs" class="flex-1 flex flex-col min-h-0">
        <template #default="{ activeTab: currentTab }">
          <!-- Files Tab -->
          <div v-if="currentTab === 'files'" class="flex-1 flex flex-col min-h-0">
            <div class="grid grid-cols-4 gap-4 flex-1 min-h-0">
              <!-- File list sidebar -->
              <div class="col-span-1">
                <div class="card h-full">
                  <div class="card-header text-sm">Files</div>
                  <div class="card-body p-0">
                    <ul>
                      <li
                        v-for="file in skill.files"
                        :key="file.path"
                        class="px-4 py-2 cursor-pointer transition-colors"
                        :style="{
                          backgroundColor: activeFile === file.path ? 'rgba(59, 130, 246, 0.1)' : 'transparent',
                        }"
                        @click="loadFile(file.path)"
                      >
                        <div class="flex items-center justify-between">
                          <span
                            class="text-sm font-mono truncate"
                            :style="{ color: activeFile === file.path ? 'var(--accent-primary)' : 'var(--text-primary)' }"
                          >
                            {{ file.path }}
                          </span>
                          <span
                            v-if="fileContents[file.path] !== originalContents[file.path]"
                            class="w-2 h-2 rounded-full"
                            style="background-color: #eab308;"
                            title="Unsaved changes"
                          />
                        </div>
                      </li>
                    </ul>
                  </div>
                </div>
              </div>

              <!-- Monaco Editor -->
              <div class="col-span-3 flex flex-col min-h-0">
                <div class="card flex-1 flex flex-col min-h-0">
                  <div class="card-header flex justify-between items-center py-2">
                    <span class="font-mono text-sm">{{ activeFile }}</span>
                    <div class="flex items-center gap-2">
                      <span class="text-xs px-2 py-1 rounded" style="background-color: var(--bg-tertiary); color: var(--text-muted);">
                        {{ getFileLanguage(activeFile) }}
                      </span>
                      <button
                        class="btn btn-sm btn-secondary"
                        :disabled="!hasChanges || saving"
                        @click="saveFile"
                      >
                        Save File
                      </button>
                    </div>
                  </div>
                  <div class="flex-1 min-h-0">
                    <CodeEditor
                      v-model="fileContent"
                      :language="getFileLanguage(activeFile)"
                      height="100%"
                      @save="saveFile"
                    />
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- Metadata Tab -->
          <div v-else-if="currentTab === 'metadata'" class="overflow-auto">
            <MetadataEditor v-model="metadata" />
          </div>

          <!-- Scripts Tab -->
          <div v-else-if="currentTab === 'scripts'">
            <ScriptManager
              :files="skill.files"
              :active-file="activeFile"
              @select="loadFile"
              @create="handleCreateFile"
              @delete="handleDeleteFile"
            />
          </div>

          <!-- Preview Tab -->
          <div v-else-if="currentTab === 'preview'" class="overflow-auto">
            <MarkdownPreview :content="skillMdContent" />
          </div>
        </template>
      </TabPanel>
    </div>
  </div>
</template>

<style scoped>
.card {
  display: flex;
  flex-direction: column;
}

.card-body {
  flex: 1;
  min-height: 0;
}
</style>
