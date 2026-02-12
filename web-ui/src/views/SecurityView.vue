<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'
import StatusBadge from '../components/common/StatusBadge.vue'
import TabPanel from '../components/common/TabPanel.vue'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import EmptyState from '../components/common/EmptyState.vue'
import { useSecurity } from '../composables/useSecurity'

const {
  scanResults,
  skillHistory,
  loading,
  scanningAll,
  error,
  cleanCount,
  warningCount,
  criticalCount,
  notScannedCount,
  loadSummary,
  loadResults,
  scanSkill,
  scanAll,
  loadSkillHistory,
} = useSecurity()

const activeTab = ref('overview')
const statusFilter = ref<'all' | 'CLEAN' | 'WARNING' | 'CRITICAL'>('all')
const expandedResult = ref<string | null>(null)
const selectedSkill = ref('')
const scanningSkill = ref<string | null>(null)

const tabs = [
  { id: 'overview', label: 'Overview' },
  { id: 'scans', label: 'Scan Results' },
  { id: 'history', label: 'History' },
]

onMounted(async () => {
  await Promise.all([loadSummary(), loadResults()])
})

const filteredResults = computed(() => {
  if (statusFilter.value === 'all') return scanResults.value
  return scanResults.value.filter(r => r.overall_status === statusFilter.value)
})

const skillNames = computed(() => {
  return [...new Set(scanResults.value.map(r => r.skill_name))].sort()
})

const selectedSkillHistory = computed(() => {
  if (!selectedSkill.value) return []
  return skillHistory.value[selectedSkill.value] || []
})

watch(selectedSkill, async (name) => {
  if (name) {
    await loadSkillHistory(name)
  }
})

async function handleScanSkill(skillName: string) {
  scanningSkill.value = skillName
  await scanSkill(skillName)
  scanningSkill.value = null
}

async function handleScanAll() {
  await scanAll()
}

function toggleExpand(skillName: string) {
  expandedResult.value = expandedResult.value === skillName ? null : skillName
}

function statusToBadge(status: string): 'clean' | 'warning' | 'critical' | 'error' | 'pending' {
  switch (status.toUpperCase()) {
    case 'CLEAN': return 'clean'
    case 'WARNING': return 'warning'
    case 'CRITICAL': return 'critical'
    case 'ERROR': return 'error'
    default: return 'pending'
  }
}

function formatDate(dateStr: string): string {
  try {
    const d = new Date(dateStr)
    return d.toLocaleString()
  } catch {
    return dateStr
  }
}

function severityColor(severity: string): string {
  switch (severity) {
    case 'Critical': return '#ef4444'
    case 'Warning': return '#eab308'
    case 'Info': return '#3b82f6'
    default: return 'var(--text-muted)'
  }
}
</script>

<template>
  <div>
    <div class="flex justify-between items-center mb-6">
      <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Security Scanner</h1>
      <button
        class="btn btn-primary"
        :disabled="scanningAll"
        @click="handleScanAll"
      >
        <svg v-if="scanningAll" class="w-4 h-4 mr-2 animate-spin" fill="none" viewBox="0 0 24 24">
          <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"/>
          <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"/>
        </svg>
        <svg v-else class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12.75L11.25 15 15 9.75m-3-7.036A11.959 11.959 0 013.598 6 11.99 11.99 0 003 9.749c0 5.592 3.824 10.29 9 11.623 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.571-.598-3.751h-.152c-3.196 0-6.1-1.248-8.25-3.285z" />
        </svg>
        {{ scanningAll ? 'Scanning...' : 'Scan All Skills' }}
      </button>
    </div>

    <!-- Error Banner -->
    <div v-if="error" class="mb-4 p-3 rounded-lg" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3);">
      <p class="text-sm" style="color: #ef4444;">{{ error }}</p>
    </div>

    <TabPanel :tabs="tabs" v-model="activeTab">
      <template #default="{ activeTab: currentTab }">

        <!-- Overview Tab -->
        <div v-if="currentTab === 'overview'">
          <!-- Summary Cards -->
          <div class="grid grid-cols-1 md:grid-cols-4 gap-4 mb-6">
            <div class="card">
              <div class="card-body text-center">
                <p class="text-3xl font-bold" style="color: #22c55e;">{{ cleanCount }}</p>
                <p class="text-sm" style="color: var(--text-muted);">Clean</p>
              </div>
            </div>
            <div class="card">
              <div class="card-body text-center">
                <p class="text-3xl font-bold" style="color: #eab308;">{{ warningCount }}</p>
                <p class="text-sm" style="color: var(--text-muted);">Warnings</p>
              </div>
            </div>
            <div class="card">
              <div class="card-body text-center">
                <p class="text-3xl font-bold" style="color: #ef4444;">{{ criticalCount }}</p>
                <p class="text-sm" style="color: var(--text-muted);">Critical</p>
              </div>
            </div>
            <div class="card">
              <div class="card-body text-center">
                <p class="text-3xl font-bold" style="color: var(--text-muted);">{{ notScannedCount }}</p>
                <p class="text-sm" style="color: var(--text-muted);">Not Scanned</p>
              </div>
            </div>
          </div>

          <!-- Skills List -->
          <LoadingSpinner v-if="loading && scanResults.length === 0" />

          <div v-else-if="scanResults.length > 0" class="card">
            <div class="card-header flex items-center justify-between">
              <span>Skills Security Status</span>
              <span class="text-xs" style="color: var(--text-muted);">{{ scanResults.length }} scanned</span>
            </div>
            <div class="card-body p-0">
              <div
                v-for="result in scanResults"
                :key="result.skill_name"
                class="flex items-center justify-between px-4 py-3"
                style="border-bottom: 1px solid var(--border-color);"
              >
                <div class="flex items-center gap-3">
                  <span style="color: var(--text-primary);">{{ result.skill_name }}</span>
                  <span class="text-xs" style="color: var(--text-muted);">
                    {{ result.issues.length }} issue{{ result.issues.length !== 1 ? 's' : '' }}
                  </span>
                </div>
                <div class="flex items-center gap-3">
                  <StatusBadge :status="statusToBadge(result.overall_status)" size="sm" />
                  <button
                    class="btn btn-secondary text-xs px-2 py-1"
                    :disabled="scanningSkill === result.skill_name"
                    @click="handleScanSkill(result.skill_name)"
                  >
                    <svg v-if="scanningSkill === result.skill_name" class="w-3 h-3 mr-1 animate-spin" fill="none" viewBox="0 0 24 24">
                      <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"/>
                      <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"/>
                    </svg>
                    {{ scanningSkill === result.skill_name ? 'Scanning...' : 'Scan' }}
                  </button>
                </div>
              </div>
            </div>
          </div>

          <EmptyState
            v-else
            title="No scan results"
            description="Click 'Scan All Skills' to scan your installed skills for security issues."
          />
        </div>

        <!-- Scan Results Tab -->
        <div v-if="currentTab === 'scans'">
          <!-- Filter Buttons -->
          <div class="flex items-center gap-2 mb-4">
            <button
              v-for="filter in [{ key: 'all', label: 'All' }, { key: 'CLEAN', label: 'Clean' }, { key: 'WARNING', label: 'Warning' }, { key: 'CRITICAL', label: 'Critical' }]"
              :key="filter.key"
              class="btn text-xs px-3 py-1"
              :style="{
                backgroundColor: statusFilter === filter.key ? 'var(--accent-primary)' : 'var(--bg-tertiary)',
                color: statusFilter === filter.key ? 'white' : 'var(--text-secondary)',
              }"
              @click="statusFilter = filter.key as any"
            >
              {{ filter.label }}
            </button>
          </div>

          <LoadingSpinner v-if="loading && scanResults.length === 0" />

          <div v-else-if="filteredResults.length > 0" class="flex flex-col gap-2">
            <div
              v-for="result in filteredResults"
              :key="result.skill_name"
              class="card overflow-hidden"
            >
              <!-- Header (clickable) -->
              <div
                class="flex items-center justify-between px-4 py-3 cursor-pointer"
                style="background-color: var(--bg-secondary);"
                @click="toggleExpand(result.skill_name)"
              >
                <div class="flex items-center gap-3">
                  <svg
                    class="w-4 h-4 transition-transform"
                    :class="{ 'rotate-90': expandedResult === result.skill_name }"
                    style="color: var(--text-muted);"
                    fill="none" viewBox="0 0 24 24" stroke="currentColor"
                  >
                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
                  </svg>
                  <span class="font-medium" style="color: var(--text-primary);">{{ result.skill_name }}</span>
                  <StatusBadge :status="statusToBadge(result.overall_status)" size="sm" />
                </div>
                <div class="flex items-center gap-3 text-xs" style="color: var(--text-muted);">
                  <span>{{ result.issues.length }} issues</span>
                  <span>{{ result.urls_found.length }} URLs</span>
                  <span>{{ result.patterns_found.length }} patterns</span>
                  <span v-if="result.scan_time">{{ formatDate(result.scan_time) }}</span>
                </div>
              </div>

              <!-- Expanded Details -->
              <div v-if="expandedResult === result.skill_name" class="px-4 py-3" style="border-top: 1px solid var(--border-color);">
                <!-- Summary -->
                <p class="text-sm mb-3" style="color: var(--text-secondary);">{{ result.summary }}</p>

                <!-- Issues -->
                <div v-if="result.issues.length > 0" class="mb-4">
                  <h4 class="text-sm font-medium mb-2" style="color: var(--text-primary);">Issues</h4>
                  <div class="flex flex-col gap-2">
                    <div
                      v-for="(issue, idx) in result.issues"
                      :key="idx"
                      class="p-2 rounded text-sm"
                      style="background-color: var(--bg-tertiary);"
                    >
                      <div class="flex items-center gap-2 mb-1">
                        <span class="text-xs font-medium px-1.5 py-0.5 rounded" :style="{ color: severityColor(issue.severity), backgroundColor: severityColor(issue.severity) + '1a' }">
                          {{ issue.severity }}
                        </span>
                        <span class="text-xs px-1.5 py-0.5 rounded" style="background-color: var(--bg-secondary); color: var(--text-muted);">{{ issue.category }}</span>
                      </div>
                      <p style="color: var(--text-secondary);">{{ issue.message }}</p>
                      <p v-if="issue.file" class="text-xs mt-1" style="color: var(--text-muted);">
                        {{ issue.file }}<span v-if="issue.line">:{{ issue.line }}</span>
                      </p>
                      <p v-if="issue.recommendation" class="text-xs mt-1" style="color: var(--accent-primary);">
                        {{ issue.recommendation }}
                      </p>
                    </div>
                  </div>
                </div>

                <!-- URLs Found -->
                <div v-if="result.urls_found.length > 0" class="mb-4">
                  <h4 class="text-sm font-medium mb-2" style="color: var(--text-primary);">URLs Found</h4>
                  <div class="flex flex-col gap-1">
                    <div
                      v-for="(url, idx) in result.urls_found"
                      :key="idx"
                      class="p-2 rounded text-xs flex items-start justify-between gap-2"
                      style="background-color: var(--bg-tertiary);"
                    >
                      <div>
                        <p class="font-mono break-all" style="color: var(--text-secondary);">{{ url.url }}</p>
                        <p style="color: var(--text-muted);">{{ url.file }}:{{ url.line }}</p>
                      </div>
                      <StatusBadge
                        :status="url.reputation === 'Safe' ? 'clean' : url.reputation === 'Malicious' ? 'critical' : 'warning'"
                        size="sm"
                      />
                    </div>
                  </div>
                </div>

                <!-- Pattern Matches -->
                <div v-if="result.patterns_found.length > 0">
                  <h4 class="text-sm font-medium mb-2" style="color: var(--text-primary);">Pattern Matches</h4>
                  <div class="flex flex-col gap-1">
                    <div
                      v-for="(pattern, idx) in result.patterns_found"
                      :key="idx"
                      class="p-2 rounded text-xs"
                      style="background-color: var(--bg-tertiary);"
                    >
                      <div class="flex items-center gap-2 mb-1">
                        <span class="font-medium" style="color: var(--text-primary);">{{ pattern.pattern_name }}</span>
                        <span class="px-1.5 py-0.5 rounded" :style="{ color: severityColor(pattern.severity), backgroundColor: severityColor(pattern.severity) + '1a' }">
                          {{ pattern.severity }}
                        </span>
                      </div>
                      <p style="color: var(--text-secondary);">{{ pattern.pattern_description }}</p>
                      <p class="font-mono mt-1" style="color: var(--text-muted);">{{ pattern.file }}:{{ pattern.line }}</p>
                      <p class="font-mono mt-1 break-all" style="color: var(--text-muted);">matched: {{ pattern.matched_text }}</p>
                    </div>
                  </div>
                </div>

                <!-- No findings -->
                <p v-if="result.issues.length === 0 && result.urls_found.length === 0 && result.patterns_found.length === 0" class="text-sm" style="color: var(--text-muted);">
                  No issues, URLs, or patterns found. This skill appears clean.
                </p>
              </div>
            </div>
          </div>

          <EmptyState
            v-else-if="statusFilter !== 'all'"
            title="No matching results"
            description="No scan results match the selected filter."
          />

          <EmptyState
            v-else
            title="No scan results"
            description="Run a scan to see detailed results here."
          />
        </div>

        <!-- History Tab -->
        <div v-if="currentTab === 'history'">
          <div class="mb-4">
            <select
              v-model="selectedSkill"
              class="input w-full max-w-xs"
            >
              <option value="" disabled>Select a skill...</option>
              <option v-for="name in skillNames" :key="name" :value="name">{{ name }}</option>
            </select>
          </div>

          <LoadingSpinner v-if="loading && selectedSkill" />

          <div v-else-if="selectedSkillHistory.length > 0" class="flex flex-col gap-2">
            <div
              v-for="scan in selectedSkillHistory"
              :key="scan.id || scan.scan_time"
              class="card p-4"
            >
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-3">
                  <StatusBadge :status="statusToBadge(scan.overall_status)" size="sm" />
                  <span class="text-sm" style="color: var(--text-muted);">{{ formatDate(scan.scan_time) }}</span>
                </div>
                <span class="text-xs" style="color: var(--text-muted);">
                  {{ scan.issues.length }} issue{{ scan.issues.length !== 1 ? 's' : '' }}
                </span>
              </div>
              <p class="text-sm" style="color: var(--text-secondary);">{{ scan.summary }}</p>

              <!-- Brief issue list -->
              <div v-if="scan.issues.length > 0" class="mt-2 flex flex-wrap gap-1">
                <span
                  v-for="(issue, idx) in scan.issues.slice(0, 5)"
                  :key="idx"
                  class="text-xs px-1.5 py-0.5 rounded"
                  :style="{ color: severityColor(issue.severity), backgroundColor: severityColor(issue.severity) + '1a' }"
                >
                  {{ issue.category }}
                </span>
                <span v-if="scan.issues.length > 5" class="text-xs" style="color: var(--text-muted);">
                  +{{ scan.issues.length - 5 }} more
                </span>
              </div>
            </div>
          </div>

          <EmptyState
            v-else-if="selectedSkill"
            title="No history"
            description="No scan history found for this skill."
          />

          <EmptyState
            v-else
            title="Select a skill"
            description="Choose a skill from the dropdown to view its scan history."
          />
        </div>
      </template>
    </TabPanel>
  </div>
</template>
