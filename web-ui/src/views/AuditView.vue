<script setup lang="ts">
import DataTable from '../components/common/DataTable.vue'
import type { AuditEntry } from '../types/audit'

const mockEntries: AuditEntry[] = [
  {
    id: 1,
    timestamp: new Date().toISOString(),
    event_type: 'execution_success',
    skill_name: 'demo-echo',
    user: 'user',
    hostname: 'localhost',
    success: true,
    details: 'Executed with input: {"message": "hello"}',
    duration_ms: 150,
  },
  {
    id: 2,
    timestamp: new Date(Date.now() - 3600000).toISOString(),
    event_type: 'install',
    skill_name: 'hello-python',
    registry: 'kungfu-public',
    user: 'user',
    hostname: 'localhost',
    success: true,
    details: 'Installed version 1.0.0',
  },
  {
    id: 3,
    timestamp: new Date(Date.now() - 7200000).toISOString(),
    event_type: 'scan',
    skill_name: 'demo-echo',
    user: 'user',
    hostname: 'localhost',
    success: true,
    details: 'Clean - no issues found',
  },
]

const columns = [
  { key: 'timestamp', label: 'Time', sortable: true },
  { key: 'event_type', label: 'Event', sortable: true },
  { key: 'skill_name', label: 'Skill', sortable: true },
  { key: 'success', label: 'Status', sortable: true },
  { key: 'details', label: 'Details' },
]

function formatTime(timestamp: string) {
  return new Date(timestamp).toLocaleString()
}
</script>

<template>
  <div>
    <div class="flex justify-between items-center mb-6">
      <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Audit Log</h1>
      <div class="flex gap-3">
        <button class="btn btn-secondary">
          <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 4a1 1 0 011-1h16a1 1 0 011 1v2.586a1 1 0 01-.293.707l-6.414 6.414a1 1 0 00-.293.707V17l-4 4v-6.586a1 1 0 00-.293-.707L3.293 7.293A1 1 0 013 6.586V4z" />
          </svg>
          Filter
        </button>
        <button class="btn btn-secondary">
          <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
          </svg>
          Export
        </button>
      </div>
    </div>

    <div class="card">
      <DataTable :columns="columns" :data="mockEntries">
        <template #cell-timestamp="{ value }">
          <span class="text-sm font-mono">{{ formatTime(value) }}</span>
        </template>
        <template #cell-event_type="{ value }">
          <span class="badge badge-blue">{{ value }}</span>
        </template>
        <template #cell-skill_name="{ value }">
          <span class="font-mono text-sm">{{ value || '-' }}</span>
        </template>
        <template #cell-success="{ value }">
          <span
            class="inline-flex items-center gap-1"
            :style="{ color: value ? '#22c55e' : '#ef4444' }"
          >
            <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                v-if="value"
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
                d="M6 18L18 6M6 6l12 12"
              />
            </svg>
            {{ value ? 'Success' : 'Failed' }}
          </span>
        </template>
        <template #cell-details="{ value }">
          <span class="text-sm truncate max-w-xs block" style="color: var(--text-muted);">
            {{ value }}
          </span>
        </template>
      </DataTable>
    </div>

    <p class="mt-4 text-sm" style="color: var(--text-muted);">
      Full audit log with filtering and export will be implemented in Phase 7.
    </p>
  </div>
</template>
