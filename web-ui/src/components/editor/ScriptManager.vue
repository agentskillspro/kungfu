<script setup lang="ts">
import { ref } from 'vue'

interface ScriptFile {
  path: string
  size: number
  isNew?: boolean
}

const props = defineProps<{
  files: ScriptFile[]
  activeFile: string
}>()

const emit = defineEmits<{
  (e: 'select', path: string): void
  (e: 'create', name: string, template: string): void
  (e: 'delete', path: string): void
  (e: 'rename', oldPath: string, newPath: string): void
}>()

const showNewFileModal = ref(false)
const newFileName = ref('')
const newFileTemplate = ref('python')
const newFileError = ref<string | null>(null)

const showDeleteConfirm = ref(false)
const fileToDelete = ref<string | null>(null)

const templates = [
  { id: 'python', name: 'Python Script', ext: '.py', icon: 'M12 14l9-5-9-5-9 5 9 5zm0 7l-9-5 9-5 9 5-9 5z' },
  { id: 'bash', name: 'Bash Script', ext: '.sh', icon: 'M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z' },
  { id: 'json', name: 'JSON File', ext: '.json', icon: 'M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4' },
  { id: 'text', name: 'Text File', ext: '.txt', icon: 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z' },
]

function getFileIcon(path: string): string {
  const ext = path.split('.').pop()?.toLowerCase()
  const iconMap: Record<string, string> = {
    'py': 'M12 14l9-5-9-5-9 5 9 5zm0 7l-9-5 9-5 9 5-9 5z',
    'sh': 'M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z',
    'md': 'M7 8h10M7 12h4m1 8l-4-4H5a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v8a2 2 0 01-2 2h-3l-4 4z',
    'json': 'M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4',
  }
  return iconMap[ext || ''] || 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z'
}

function getFileColor(path: string): string {
  const ext = path.split('.').pop()?.toLowerCase()
  const colorMap: Record<string, string> = {
    'py': '#3b82f6',
    'sh': '#22c55e',
    'md': '#8b5cf6',
    'json': '#eab308',
  }
  return colorMap[ext || ''] || 'var(--text-muted)'
}

function openNewFileModal() {
  newFileName.value = ''
  newFileTemplate.value = 'python'
  newFileError.value = null
  showNewFileModal.value = true
}

function createFile() {
  newFileError.value = null

  const name = newFileName.value.trim()
  if (!name) {
    newFileError.value = 'File name is required'
    return
  }

  // Add extension if not provided
  const template = templates.find(t => t.id === newFileTemplate.value)
  let fileName = name
  if (template && !name.includes('.')) {
    fileName = name + template.ext
  }

  // Check for duplicates
  if (props.files.some(f => f.path === fileName)) {
    newFileError.value = 'A file with this name already exists'
    return
  }

  emit('create', fileName, newFileTemplate.value)
  showNewFileModal.value = false
}

function confirmDelete(path: string) {
  if (path === 'SKILL.md') {
    return // Cannot delete SKILL.md
  }
  fileToDelete.value = path
  showDeleteConfirm.value = true
}

function deleteFile() {
  if (fileToDelete.value) {
    emit('delete', fileToDelete.value)
  }
  showDeleteConfirm.value = false
  fileToDelete.value = null
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}
</script>

<template>
  <div class="space-y-4">
    <!-- Header -->
    <div class="flex justify-between items-center">
      <h3 class="text-sm font-medium" style="color: var(--text-secondary);">Project Files</h3>
      <button class="btn btn-sm btn-primary" @click="openNewFileModal">
        <svg class="w-4 h-4 mr-1" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
        </svg>
        New File
      </button>
    </div>

    <!-- File List -->
    <div class="card">
      <div class="card-body p-0">
        <ul class="divide-y" style="border-color: var(--border-color);">
          <li
            v-for="file in files"
            :key="file.path"
            class="flex items-center justify-between px-4 py-3 cursor-pointer transition-colors hover:bg-opacity-50"
            :class="{ 'bg-opacity-10': activeFile === file.path }"
            :style="{
              backgroundColor: activeFile === file.path ? 'var(--accent-primary)' : 'transparent',
            }"
            @click="emit('select', file.path)"
          >
            <div class="flex items-center gap-3">
              <svg
                class="w-5 h-5"
                :style="{ color: getFileColor(file.path) }"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
              >
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" :d="getFileIcon(file.path)" />
              </svg>
              <div>
                <span
                  class="text-sm font-mono"
                  :style="{ color: activeFile === file.path ? 'var(--accent-primary)' : 'var(--text-primary)' }"
                >
                  {{ file.path }}
                </span>
                <span v-if="file.isNew" class="ml-2 text-xs px-1.5 py-0.5 rounded" style="background-color: rgba(34, 197, 94, 0.1); color: #22c55e;">
                  new
                </span>
              </div>
            </div>
            <div class="flex items-center gap-2">
              <span class="text-xs" style="color: var(--text-muted);">{{ formatSize(file.size) }}</span>
              <button
                v-if="file.path !== 'SKILL.md'"
                class="p-1 rounded hover:bg-opacity-10 transition-colors"
                style="color: var(--text-muted);"
                @click.stop="confirmDelete(file.path)"
                title="Delete file"
              >
                <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
                </svg>
              </button>
            </div>
          </li>
        </ul>
      </div>
    </div>

    <!-- New File Modal -->
    <div
      v-if="showNewFileModal"
      class="fixed inset-0 z-50 flex items-center justify-center"
      style="background-color: rgba(0, 0, 0, 0.5);"
      @click.self="showNewFileModal = false"
    >
      <div class="card w-full max-w-md mx-4">
        <div class="card-header flex justify-between items-center">
          <span>Create New File</span>
          <button class="text-lg" style="color: var(--text-muted);" @click="showNewFileModal = false">&times;</button>
        </div>
        <div class="card-body space-y-4">
          <div>
            <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">File Name</label>
            <input
              v-model="newFileName"
              type="text"
              class="input"
              placeholder="my-script"
              @keyup.enter="createFile"
            />
            <p v-if="newFileError" class="mt-1 text-sm" style="color: #ef4444;">{{ newFileError }}</p>
          </div>

          <div>
            <label class="block text-sm font-medium mb-2" style="color: var(--text-secondary);">Template</label>
            <div class="grid grid-cols-2 gap-2">
              <button
                v-for="template in templates"
                :key="template.id"
                class="flex items-center gap-2 p-3 rounded-lg border transition-colors"
                :style="{
                  borderColor: newFileTemplate === template.id ? 'var(--accent-primary)' : 'var(--border-color)',
                  backgroundColor: newFileTemplate === template.id ? 'rgba(59, 130, 246, 0.1)' : 'transparent',
                }"
                @click="newFileTemplate = template.id"
              >
                <svg class="w-5 h-5" style="color: var(--text-muted);" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" :d="template.icon" />
                </svg>
                <span class="text-sm" style="color: var(--text-primary);">{{ template.name }}</span>
              </button>
            </div>
          </div>

          <div class="flex justify-end gap-2 pt-2">
            <button class="btn btn-secondary" @click="showNewFileModal = false">Cancel</button>
            <button class="btn btn-primary" @click="createFile">Create</button>
          </div>
        </div>
      </div>
    </div>

    <!-- Delete Confirmation Modal -->
    <div
      v-if="showDeleteConfirm"
      class="fixed inset-0 z-50 flex items-center justify-center"
      style="background-color: rgba(0, 0, 0, 0.5);"
      @click.self="showDeleteConfirm = false"
    >
      <div class="card w-full max-w-sm mx-4">
        <div class="card-header">Delete File</div>
        <div class="card-body">
          <p style="color: var(--text-secondary);">
            Are you sure you want to delete <code class="font-mono" style="color: var(--text-primary);">{{ fileToDelete }}</code>?
          </p>
          <p class="mt-2 text-sm" style="color: var(--text-muted);">This action cannot be undone.</p>
          <div class="flex justify-end gap-2 mt-4">
            <button class="btn btn-secondary" @click="showDeleteConfirm = false">Cancel</button>
            <button class="btn" style="background-color: #ef4444; color: white;" @click="deleteFile">Delete</button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
