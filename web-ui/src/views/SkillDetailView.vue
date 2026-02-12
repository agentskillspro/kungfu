<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSkills } from '../composables/useSkills'
import { useSkillExecution } from '../composables/useSkillExecution'
import type { SkillDetails } from '../types/skill'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import StatusBadge from '../components/common/StatusBadge.vue'
import VersionHistory from '../components/version/VersionHistory.vue'
import { securityApi } from '../api/security'
import type { ScanResult } from '../types/security'

const route = useRoute()
const router = useRouter()
const { getSkillDetails } = useSkills()

const skillName = computed(() => route.params.name as string)
const skill = ref<SkillDetails | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)

// Security status
const securityStatus = ref<ScanResult | null>(null)
const securityLoading = ref(false)

// Execution
const { executing, result, execute } = useSkillExecution(skillName)
const argsJson = ref('{}')
const argsError = ref<string | null>(null)

// Version management
const showVersionPanel = ref(false)

onMounted(async () => {
  loading.value = true
  skill.value = await getSkillDetails(skillName.value)
  loading.value = false
  if (!skill.value) {
    error.value = 'Skill not found'
  }

  // Load security status
  loadSecurityStatus()
})

async function loadSecurityStatus() {
  securityLoading.value = true
  try {
    const allResults = await securityApi.getResults()
    const skillResult = allResults.find(r => r.skill_name === skillName.value)
    if (skillResult) {
      securityStatus.value = skillResult
    }
  } catch (e) {
    // Security status not available
  } finally {
    securityLoading.value = false
  }
}

async function runSecurityScan() {
  securityLoading.value = true
  try {
    securityStatus.value = await securityApi.scan(skillName.value)
  } catch (e) {
    console.error('Error scanning:', e)
  } finally {
    securityLoading.value = false
  }
}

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

function handleVersionRollback() {
  // Reload skill details after rollback
  getSkillDetails(skillName.value).then(details => {
    skill.value = details
  })
}
</script>

<template>
  <div>
    <!-- Breadcrumb -->
    <nav class="mb-4">
      <ol class="flex items-center space-x-2 text-sm" style="color: var(--text-muted);">
        <li>
          <router-link to="/skills" class="hover:underline" style="color: var(--text-muted);">Skills</router-link>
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
      <button class="mt-2 btn btn-secondary btn-sm" @click="router.push('/skills')">Back to Skills</button>
    </div>

    <!-- Content -->
    <div v-else-if="skill" class="space-y-6">
      <!-- Header -->
      <div class="flex justify-between items-start">
        <div class="flex items-center gap-4">
          <div>
            <div class="flex items-center gap-3">
              <h1 class="text-2xl font-bold" style="color: var(--text-primary);">{{ skill.name }}</h1>
              <!-- Security Status Badge -->
              <StatusBadge
                v-if="securityStatus"
                :status="securityStatus.overall_status.toLowerCase() as any"
                size="sm"
              />
              <span
                v-else-if="securityLoading"
                class="text-xs px-2 py-1 rounded"
                style="background-color: var(--bg-tertiary); color: var(--text-muted);"
              >
                Checking...
              </span>
            </div>
            <p class="mt-1" style="color: var(--text-muted);">{{ skill.description }}</p>
          </div>
        </div>
        <div class="flex items-center gap-2">
          <button
            class="btn btn-secondary"
            @click="showVersionPanel = !showVersionPanel"
            :class="{ 'btn-active': showVersionPanel }"
          >
            <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M7 7h.01M7 3h5c.512 0 1.024.195 1.414.586l7 7a2 2 0 010 2.828l-7 7a2 2 0 01-2.828 0l-7-7A2 2 0 013 12V7a4 4 0 014-4z" />
            </svg>
            Versions
          </button>
          <button
            v-if="!securityStatus"
            class="btn btn-secondary"
            @click="runSecurityScan"
            :disabled="securityLoading"
          >
            <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12.75L11.25 15 15 9.75m-3-7.036A11.959 11.959 0 013.598 6 11.99 11.99 0 003 9.749c0 5.592 3.824 10.29 9 11.623 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.571-.598-3.751h-.152c-3.196 0-6.1-1.248-8.25-3.285z" />
            </svg>
            Scan
          </button>
          <router-link :to="`/skills/${skill.name}/edit`" class="btn btn-primary">
            <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z" />
            </svg>
            Edit
          </router-link>
        </div>
      </div>

      <!-- Security Issues Banner -->
      <div
        v-if="securityStatus && securityStatus.issues.length > 0"
        class="rounded-lg p-4"
        :style="{
          backgroundColor: securityStatus.overall_status === 'CRITICAL' ? 'rgba(239, 68, 68, 0.1)' : 'rgba(234, 179, 8, 0.1)',
          borderColor: securityStatus.overall_status === 'CRITICAL' ? 'rgba(239, 68, 68, 0.2)' : 'rgba(234, 179, 8, 0.2)',
          border: '1px solid',
        }"
      >
        <div class="flex items-start gap-3">
          <svg
            class="w-5 h-5 mt-0.5"
            :style="{ color: securityStatus.overall_status === 'CRITICAL' ? '#ef4444' : '#eab308' }"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
          </svg>
          <div>
            <p
              class="font-medium"
              :style="{ color: securityStatus.overall_status === 'CRITICAL' ? '#ef4444' : '#eab308' }"
            >
              {{ securityStatus.issues.length }} security issue{{ securityStatus.issues.length !== 1 ? 's' : '' }} found
            </p>
            <ul class="mt-2 space-y-1 text-sm" style="color: var(--text-secondary);">
              <li v-for="issue in securityStatus.issues.slice(0, 3)" :key="issue.message">
                {{ issue.message }}
              </li>
              <li v-if="securityStatus.issues.length > 3" style="color: var(--text-muted);">
                ...and {{ securityStatus.issues.length - 3 }} more
              </li>
            </ul>
            <router-link
              :to="`/security?skill=${skill.name}`"
              class="inline-block mt-2 text-sm underline"
              :style="{ color: securityStatus.overall_status === 'CRITICAL' ? '#ef4444' : '#eab308' }"
            >
              View full security report
            </router-link>
          </div>
        </div>
      </div>

      <div class="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <!-- Left column: Info & Files -->
        <div class="lg:col-span-2 space-y-6">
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

        <!-- Right sidebar: Version History -->
        <div v-if="showVersionPanel" class="space-y-6">
          <VersionHistory
            :skill-name="skill.name"
            @rollback="handleVersionRollback"
          />
        </div>
      </div>
    </div>
  </div>
</template>
