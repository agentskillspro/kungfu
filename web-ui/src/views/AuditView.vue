<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import DataTable from '../components/common/DataTable.vue'
import { useAudit } from '../composables/useAudit'
import type { ServerAuditEntry } from '../types/audit'

const { entries, loading, error, loadRecent } = useAudit()
const query = ref('')
const onlyFailures = ref(false)

onMounted(() => loadRecent())

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  return entries.value.filter((e) => {
    if (onlyFailures.value && e.success) return false
    if (!q) return true
    return [e.skill_name, e.event, e.error ?? ''].some((v) => v.toLowerCase().includes(q))
  })
})

const columns = [
  { key: 'timestamp', label: 'Time', sortable: true },
  { key: 'event', label: 'Event', sortable: true },
  { key: 'skill_name', label: 'Skill', sortable: true },
  { key: 'success', label: 'Result', sortable: true },
  { key: 'duration_ms', label: 'Duration', sortable: true },
  { key: 'error', label: 'Details' },
] as const

const eventLabels: Record<string, string> = {
  execution_success: 'Ran',
  execution_failed: 'Run failed',
  script_executed: 'Script run',
  skill_not_found: 'Not found',
  policy_denied: 'Denied by policy',
  resource_limit_exceeded: 'Limit exceeded',
  skill_created: 'Created',
  skill_updated: 'Edited',
  skill_deleted: 'Deleted',
  scan_blocked: 'Blocked by scan',
}

function badgeClass(event: string) {
  if (event === 'scan_blocked' || event === 'policy_denied') return 'badge badge-red'
  if (event.endsWith('failed') || event === 'resource_limit_exceeded') return 'badge badge-yellow'
  return 'badge badge-blue'
}

function formatTime(timestamp: string) {
  return new Date(timestamp).toLocaleString()
}

function exportJson() {
  const blob = new Blob([JSON.stringify(filtered.value, null, 2)], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `kungfu-audit-${new Date().toISOString().slice(0, 19)}.json`
  a.click()
  URL.revokeObjectURL(url)
}

const rowKey = 'request_id' as keyof ServerAuditEntry
</script>

<template>
  <div>
    <div class="flex flex-wrap justify-between items-center gap-4 mb-6">
      <div>
        <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Audit Log</h1>
        <p class="text-sm mt-1" style="color: var(--text-muted);">
          Every run, edit and blocked skill on this server, newest first.
        </p>
      </div>
      <div class="flex flex-wrap gap-3 items-center">
        <input v-model="query" type="search" class="input w-72" placeholder="Filter by skill, event or error" aria-label="Filter audit log" />
        <label class="flex items-center gap-2 text-sm" style="color: var(--text-secondary);">
          <input v-model="onlyFailures" type="checkbox" /> Failures only
        </label>
        <button class="btn btn-secondary" :disabled="loading" @click="loadRecent()">Refresh</button>
        <button class="btn btn-secondary" :disabled="!filtered.length" @click="exportJson">Export JSON</button>
      </div>
    </div>

    <div v-if="error" class="card p-4 mb-4 text-sm text-red-500">{{ error }}</div>

    <div class="card">
      <DataTable
        :columns="columns as any"
        :data="filtered"
        :loading="loading"
        :row-key="rowKey"
        empty-message="Nothing recorded yet. Run or edit a skill and it shows up here."
      >
        <template #cell-timestamp="{ value }">
          <span class="text-sm font-mono">{{ formatTime(value) }}</span>
        </template>
        <template #cell-event="{ value }">
          <span :class="badgeClass(value)">{{ eventLabels[value] ?? value }}</span>
        </template>
        <template #cell-skill_name="{ value }">
          <span class="font-mono text-sm">{{ value || '-' }}</span>
        </template>
        <template #cell-success="{ value }">
          <span class="inline-flex items-center gap-1" :style="{ color: value ? '#22c55e' : '#ef4444' }">
            {{ value ? 'OK' : 'Failed' }}
          </span>
        </template>
        <template #cell-duration_ms="{ value }">
          <span class="text-sm font-mono" style="color: var(--text-muted);">{{ value != null ? `${value} ms` : '-' }}</span>
        </template>
        <template #cell-error="{ value }">
          <span class="text-sm truncate max-w-md block" style="color: var(--text-muted);" :title="value ?? ''">
            {{ value || '-' }}
          </span>
        </template>
      </DataTable>
    </div>

    <p class="mt-4 text-sm" style="color: var(--text-muted);">
      Showing the last {{ entries.length }} entries kept in memory. Start the server with
      <code>--audit-file</code> (or <code>KUNGFU_AUDIT_FILE</code>) to keep a permanent JSON-lines log.
    </p>
  </div>
</template>
