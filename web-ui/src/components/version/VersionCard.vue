<script setup lang="ts">
import { ref } from 'vue'
import type { SkillVersion } from '../../types/version'

const props = defineProps<{
  version: SkillVersion
  isLatest?: boolean
  isCurrent?: boolean
}>()

const emit = defineEmits<{
  (e: 'rollback', version: string): void
  (e: 'delete', version: string): void
}>()

const showDeleteConfirm = ref(false)

function formatDate(dateStr: string): string {
  const date = new Date(dateStr)
  return date.toLocaleDateString('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
}

function formatHash(hash: string): string {
  return hash.substring(0, 8)
}

function confirmDelete() {
  showDeleteConfirm.value = true
}

function handleDelete() {
  emit('delete', props.version.version)
  showDeleteConfirm.value = false
}
</script>

<template>
  <div
    class="border rounded-lg p-4 transition-colors"
    :style="{
      borderColor: isCurrent ? 'var(--accent-primary)' : 'var(--border-color)',
      backgroundColor: isCurrent ? 'rgba(59, 130, 246, 0.05)' : 'transparent',
    }"
  >
    <div class="flex items-start justify-between">
      <div class="flex items-center gap-3">
        <!-- Version icon -->
        <div
          class="w-10 h-10 rounded-lg flex items-center justify-center"
          :style="{
            backgroundColor: isLatest ? 'rgba(34, 197, 94, 0.1)' : 'var(--bg-tertiary)',
          }"
        >
          <svg
            class="w-5 h-5"
            :style="{ color: isLatest ? '#22c55e' : 'var(--text-muted)' }"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M7 7h.01M7 3h5c.512 0 1.024.195 1.414.586l7 7a2 2 0 010 2.828l-7 7a2 2 0 01-2.828 0l-7-7A2 2 0 013 12V7a4 4 0 014-4z"
            />
          </svg>
        </div>

        <!-- Version info -->
        <div>
          <div class="flex items-center gap-2">
            <span class="font-mono text-lg font-semibold" style="color: var(--text-primary);">
              v{{ version.version }}
            </span>
            <span
              v-if="isLatest"
              class="px-2 py-0.5 text-xs rounded-full"
              style="background-color: rgba(34, 197, 94, 0.1); color: #22c55e;"
            >
              latest
            </span>
            <span
              v-if="isCurrent"
              class="px-2 py-0.5 text-xs rounded-full"
              style="background-color: rgba(59, 130, 246, 0.1); color: #3b82f6;"
            >
              current
            </span>
          </div>
          <div class="text-sm" style="color: var(--text-muted);">
            {{ formatDate(version.created_at) }}
          </div>
        </div>
      </div>

      <!-- Actions -->
      <div class="flex items-center gap-2">
        <button
          v-if="!isCurrent"
          class="btn btn-sm btn-secondary"
          @click="emit('rollback', version.version)"
          title="Rollback to this version"
        >
          <svg class="w-4 h-4 mr-1" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 10h10a8 8 0 018 8v2M3 10l6 6m-6-6l6-6" />
          </svg>
          Rollback
        </button>
        <button
          v-if="!isLatest && !isCurrent"
          class="btn btn-sm"
          style="color: #ef4444;"
          @click="confirmDelete"
          title="Delete version"
        >
          <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
          </svg>
        </button>
      </div>
    </div>

    <!-- Changelog -->
    <div v-if="version.changelog" class="mt-3 pt-3 border-t" style="border-color: var(--border-color);">
      <p class="text-sm" style="color: var(--text-secondary);">
        {{ version.changelog }}
      </p>
    </div>

    <!-- Hash -->
    <div class="mt-2 flex items-center gap-2 text-xs" style="color: var(--text-muted);">
      <svg class="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M7 20l4-16m2 16l4-16M6 9h14M4 15h14" />
      </svg>
      <span class="font-mono">{{ formatHash(version.content_hash) }}</span>
    </div>

    <!-- Delete Confirmation Modal -->
    <Teleport to="body">
      <div
        v-if="showDeleteConfirm"
        class="fixed inset-0 z-50 flex items-center justify-center"
        style="background-color: rgba(0, 0, 0, 0.5);"
        @click.self="showDeleteConfirm = false"
      >
        <div class="card w-full max-w-sm mx-4">
          <div class="card-header">Delete Version</div>
          <div class="card-body">
            <p style="color: var(--text-secondary);">
              Are you sure you want to delete version <code class="font-mono" style="color: var(--text-primary);">v{{ version.version }}</code>?
            </p>
            <p class="mt-2 text-sm" style="color: var(--text-muted);">This action cannot be undone.</p>
            <div class="flex justify-end gap-2 mt-4">
              <button class="btn btn-secondary" @click="showDeleteConfirm = false">Cancel</button>
              <button class="btn" style="background-color: #ef4444; color: white;" @click="handleDelete">Delete</button>
            </div>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
