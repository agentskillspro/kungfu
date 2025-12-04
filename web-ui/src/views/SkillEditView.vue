<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSkills } from '../composables/useSkills'
import { skillsApi } from '../api/skills'
import type { SkillDetails } from '../types/skill'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'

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
const activeFile = ref('SKILL.md')
const fileContent = ref('')
const originalContent = ref('')
const hasChanges = computed(() => fileContent.value !== originalContent.value)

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
})

async function loadFile(path: string) {
  if (!skill.value) return

  try {
    // For SKILL.md, we get the full content including frontmatter
    const content = await skillsApi.getContent(skillName.value, path)
    fileContent.value = content
    originalContent.value = content
    activeFile.value = path
    error.value = null
  } catch (e) {
    error.value = `Failed to load ${path}`
  }
}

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
    originalContent.value = fileContent.value
    successMessage.value = 'File saved successfully'
    setTimeout(() => { successMessage.value = null }, 3000)

    // Reload skill details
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
  }
  return map[ext || ''] || 'plaintext'
}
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
      <button class="mt-2 btn btn-secondary btn-sm" @click="router.push('/')">Back to Skills</button>
    </div>

    <!-- Content -->
    <div v-else>
      <div class="flex justify-between items-center mb-6">
        <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Edit {{ skill.name }}</h1>
        <div class="flex items-center space-x-3">
          <!-- Success message -->
          <span v-if="successMessage" class="text-sm" style="color: #22c55e;">{{ successMessage }}</span>
          <!-- Save indicator -->
          <span v-if="hasChanges" class="text-sm" style="color: #eab308;">Unsaved changes</span>
          <router-link :to="`/skills/${skillName}`" class="btn btn-secondary">Cancel</router-link>
          <button
            class="btn btn-primary"
            :disabled="!hasChanges || saving"
            @click="saveFile"
          >
            <LoadingSpinner v-if="saving" size="sm" class="mr-2" />
            Save
          </button>
        </div>
      </div>

      <!-- Error banner -->
      <div v-if="error" class="mb-4 rounded-lg p-4" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.2);">
        <p class="text-sm" style="color: #ef4444;">{{ error }}</p>
      </div>

      <div class="grid grid-cols-4 gap-6">
        <!-- File list -->
        <div class="col-span-1">
          <div class="card">
            <div class="card-header">Files</div>
            <div class="card-body p-0">
              <ul>
                <li
                  v-for="file in skill.files"
                  :key="file.path"
                  class="px-4 py-2 cursor-pointer transition-colors file-list-item"
                  :class="{ 'file-active': activeFile === file.path }"
                  @click="loadFile(file.path)"
                >
                  <span
                    class="text-sm font-mono"
                    :style="activeFile === file.path ? 'color: var(--accent-primary);' : 'color: var(--text-primary);'"
                  >
                    {{ file.path }}
                  </span>
                </li>
              </ul>
            </div>
          </div>
        </div>

        <!-- Editor -->
        <div class="col-span-3">
          <div class="card h-full">
            <div class="card-header flex justify-between items-center">
              <span class="font-mono">{{ activeFile }}</span>
              <span class="text-xs" style="color: var(--text-muted);">{{ getFileLanguage(activeFile) }}</span>
            </div>
            <div class="p-0">
              <textarea
                v-model="fileContent"
                class="w-full h-[600px] p-4 font-mono text-sm border-0 focus:ring-0 resize-none"
                style="background-color: var(--bg-primary); color: var(--text-primary);"
                spellcheck="false"
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
