<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSkills } from '../composables/useSkills'
import { useSkillExecution } from '../composables/useSkillExecution'
import type { SkillDetails } from '../types/skill'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'

const route = useRoute()
const router = useRouter()
const { getSkillDetails } = useSkills()

const skillName = computed(() => route.params.name as string)
const skill = ref<SkillDetails | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)

// Execution
const { executing, result, execute } = useSkillExecution(skillName)
const argsJson = ref('{}')
const argsError = ref<string | null>(null)

onMounted(async () => {
  loading.value = true
  skill.value = await getSkillDetails(skillName.value)
  loading.value = false
  if (!skill.value) {
    error.value = 'Skill not found'
  }
})

async function handleExecute() {
  argsError.value = null
  try {
    const args = JSON.parse(argsJson.value)
    await execute(args)
  } catch (e) {
    argsError.value = 'Invalid JSON'
  }
}

function formatJson(value: unknown): string {
  try {
    return JSON.stringify(value, null, 2)
  } catch {
    return String(value)
  }
}
</script>

<template>
  <div>
    <!-- Breadcrumb -->
    <nav class="mb-4">
      <ol class="flex items-center space-x-2 text-sm" style="color: var(--text-muted);">
        <li>
          <router-link to="/" class="hover:underline" style="color: var(--text-muted);">Skills</router-link>
        </li>
        <li>
          <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 20 20">
            <path fill-rule="evenodd" d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z" clip-rule="evenodd" />
          </svg>
        </li>
        <li class="font-medium" style="color: var(--text-primary);">{{ skillName }}</li>
      </ol>
    </nav>

    <!-- Loading -->
    <div v-if="loading" class="py-12">
      <LoadingSpinner size="lg" />
    </div>

    <!-- Error -->
    <div v-else-if="error" class="rounded-lg p-4" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.2);">
      <p class="text-sm" style="color: #ef4444;">{{ error }}</p>
      <button class="mt-2 btn btn-secondary btn-sm" @click="router.push('/')">Back to Skills</button>
    </div>

    <!-- Content -->
    <div v-else-if="skill" class="space-y-6">
      <!-- Header -->
      <div class="flex justify-between items-start">
        <div>
          <h1 class="text-2xl font-bold" style="color: var(--text-primary);">{{ skill.name }}</h1>
          <p class="mt-1" style="color: var(--text-muted);">{{ skill.description }}</p>
        </div>
        <div class="flex space-x-2">
          <router-link :to="`/skills/${skill.name}/edit`" class="btn btn-secondary">
            Edit
          </router-link>
        </div>
      </div>

      <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <!-- Left column: Info & Files -->
        <div class="space-y-6">
          <!-- Metadata card -->
          <div class="card">
            <div class="card-header">Skill Information</div>
            <div class="card-body space-y-3">
              <div>
                <span class="text-sm font-medium" style="color: var(--text-muted);">Runtime Type</span>
                <p class="mt-1">
                  <span class="badge" :class="{
                    'badge-blue': skill.runtime_type === 'script',
                    'badge-green': skill.runtime_type === 'wasm',
                    'badge-gray': skill.runtime_type === 'none',
                  }">
                    {{ skill.runtime_type }}
                  </span>
                </p>
              </div>
              <div>
                <span class="text-sm font-medium" style="color: var(--text-muted);">Path</span>
                <p class="mt-1 text-sm font-mono" style="color: var(--text-secondary);">{{ skill.path }}</p>
              </div>
            </div>
          </div>

          <!-- Files card -->
          <div class="card">
            <div class="card-header">Files</div>
            <div class="card-body">
              <ul class="divide-y" style="border-color: var(--border-color);">
                <li v-for="file in skill.files" :key="file.path" class="py-2 flex justify-between items-center">
                  <div class="flex items-center">
                    <svg class="h-5 w-5 mr-2" style="color: var(--text-muted);" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
                    </svg>
                    <span class="text-sm font-mono" style="color: var(--text-primary);">{{ file.path }}</span>
                  </div>
                  <span class="text-xs" style="color: var(--text-muted);">{{ file.size }} bytes</span>
                </li>
              </ul>
            </div>
          </div>

          <!-- Instructions -->
          <div class="card">
            <div class="card-header">Instructions</div>
            <div class="card-body">
              <pre class="whitespace-pre-wrap text-sm p-3 rounded-lg" style="background-color: var(--bg-tertiary); color: var(--text-primary);">{{ skill.instructions || 'No instructions provided.' }}</pre>
            </div>
          </div>
        </div>

        <!-- Right column: Execution -->
        <div class="space-y-6">
          <!-- Execution panel -->
          <div class="card">
            <div class="card-header">Execute Skill</div>
            <div class="card-body space-y-4">
              <!-- Arguments input -->
              <div>
                <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Arguments (JSON)</label>
                <textarea
                  v-model="argsJson"
                  rows="6"
                  class="input font-mono text-sm"
                  placeholder="{}"
                />
                <p v-if="argsError" class="mt-1 text-sm" style="color: #ef4444;">{{ argsError }}</p>
              </div>

              <!-- Input schema hint -->
              <div v-if="skill.input_schema && Object.keys(skill.input_schema).length > 0" class="text-xs" style="color: var(--text-muted);">
                <details>
                  <summary class="cursor-pointer hover:underline">View input schema</summary>
                  <pre class="mt-2 p-2 rounded-lg overflow-auto" style="background-color: var(--bg-tertiary);">{{ formatJson(skill.input_schema) }}</pre>
                </details>
              </div>

              <!-- Execute button -->
              <button
                class="btn btn-primary w-full"
                :disabled="executing"
                @click="handleExecute"
              >
                <LoadingSpinner v-if="executing" size="sm" class="mr-2" />
                {{ executing ? 'Executing...' : 'Execute' }}
              </button>
            </div>
          </div>

          <!-- Result panel -->
          <div v-if="result" class="card">
            <div class="card-header flex justify-between items-center">
              <span>Result</span>
              <span
                class="badge"
                :class="{
                  'badge-green': result.status === 'ok',
                  'badge-blue': false,
                }"
                :style="result.status === 'error' ? 'background-color: rgba(239, 68, 68, 0.1); color: #ef4444;' : result.status === 'timeout' ? 'background-color: rgba(234, 179, 8, 0.1); color: #eab308;' : ''"
              >
                {{ result.status }}
              </span>
            </div>
            <div class="card-body space-y-3">
              <div v-if="result.output">
                <span class="text-sm font-medium" style="color: var(--text-muted);">Output</span>
                <pre class="mt-1 text-sm p-3 rounded-lg overflow-auto max-h-48" style="background-color: var(--bg-tertiary); color: var(--text-primary);">{{ formatJson(result.output) }}</pre>
              </div>
              <div v-if="result.stdout">
                <span class="text-sm font-medium" style="color: var(--text-muted);">Stdout</span>
                <pre class="mt-1 text-sm p-3 rounded-lg overflow-auto max-h-32 whitespace-pre-wrap" style="background-color: var(--bg-tertiary); color: var(--text-primary);">{{ result.stdout }}</pre>
              </div>
              <div v-if="result.stderr">
                <span class="text-sm font-medium" style="color: var(--text-muted);">Stderr</span>
                <pre class="mt-1 text-sm p-3 rounded-lg overflow-auto max-h-32 whitespace-pre-wrap" style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444;">{{ result.stderr }}</pre>
              </div>
              <div v-if="result.error">
                <span class="text-sm font-medium" style="color: var(--text-muted);">Error</span>
                <pre class="mt-1 text-sm p-3 rounded-lg" style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444;">{{ result.error }}</pre>
              </div>
              <div class="text-xs" style="color: var(--text-muted);">
                Duration: {{ result.metadata.duration_ms }}ms
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
