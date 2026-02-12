<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { versionsApi } from '../../api/versions'
import type { SkillVersion, CreateVersionRequest } from '../../types/version'
import VersionCard from './VersionCard.vue'
import LoadingSpinner from '../common/LoadingSpinner.vue'

const props = defineProps<{
  skillName: string
}>()

const emit = defineEmits<{
  (e: 'rollback', version: string): void
}>()

const versions = ref<SkillVersion[]>([])
const loading = ref(true)
const error = ref<string | null>(null)
const showCreateModal = ref(false)
const creating = ref(false)
const newChangelog = ref('')

onMounted(() => {
  loadVersions()
})

async function loadVersions() {
  loading.value = true
  error.value = null

  try {
    versions.value = await versionsApi.list(props.skillName)
  } catch (e) {
    error.value = 'Failed to load versions'
    console.error('Error loading versions:', e)
  } finally {
    loading.value = false
  }
}

async function createVersion() {
  creating.value = true
  error.value = null

  try {
    const request: CreateVersionRequest = {
      changelog: newChangelog.value || undefined,
    }
    await versionsApi.create(props.skillName, request)
    showCreateModal.value = false
    newChangelog.value = ''
    await loadVersions()
  } catch (e) {
    error.value = 'Failed to create version'
    console.error('Error creating version:', e)
  } finally {
    creating.value = false
  }
}

async function handleRollback(version: string) {
  error.value = null

  try {
    await versionsApi.rollback(props.skillName, version)
    emit('rollback', version)
    await loadVersions()
  } catch (e) {
    error.value = 'Failed to rollback'
    console.error('Error rolling back:', e)
  }
}

async function handleDelete(version: string) {
  error.value = null

  try {
    await versionsApi.delete(props.skillName, version)
    await loadVersions()
  } catch (e) {
    error.value = 'Failed to delete version'
    console.error('Error deleting version:', e)
  }
}
</script>

<template>
  <div class="version-history">
    <!-- Header -->
    <div class="flex justify-between items-center mb-4">
      <h3 class="text-lg font-semibold" style="color: var(--text-primary);">Version History</h3>
      <button class="btn btn-sm btn-primary" @click="showCreateModal = true">
        <svg class="w-4 h-4 mr-1" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
        </svg>
        Create Version
      </button>
    </div>

    <!-- Error -->
    <div
      v-if="error"
      class="mb-4 rounded-lg p-3 text-sm"
      style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444;"
    >
      {{ error }}
    </div>

    <!-- Loading -->
    <div v-if="loading" class="py-8">
      <LoadingSpinner />
    </div>

    <!-- Empty state -->
    <div
      v-else-if="versions.length === 0"
      class="text-center py-8"
      style="color: var(--text-muted);"
    >
      <svg class="w-12 h-12 mx-auto mb-3" style="color: var(--text-muted);" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M7 7h.01M7 3h5c.512 0 1.024.195 1.414.586l7 7a2 2 0 010 2.828l-7 7a2 2 0 01-2.828 0l-7-7A2 2 0 013 12V7a4 4 0 014-4z" />
      </svg>
      <p>No versions yet</p>
      <p class="text-sm mt-1">Create a version to track changes to this skill.</p>
    </div>

    <!-- Version list -->
    <div v-else class="space-y-3">
      <VersionCard
        v-for="(version, index) in versions"
        :key="version.version"
        :version="version"
        :is-latest="index === 0"
        :is-current="index === 0"
        @rollback="handleRollback"
        @delete="handleDelete"
      />
    </div>

    <!-- Create Version Modal -->
    <Teleport to="body">
      <div
        v-if="showCreateModal"
        class="fixed inset-0 z-50 flex items-center justify-center"
        style="background-color: rgba(0, 0, 0, 0.5);"
        @click.self="showCreateModal = false"
      >
        <div class="card w-full max-w-md mx-4">
          <div class="card-header flex justify-between items-center">
            <span>Create New Version</span>
            <button class="text-lg" style="color: var(--text-muted);" @click="showCreateModal = false">&times;</button>
          </div>
          <div class="card-body space-y-4">
            <div>
              <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">
                Changelog (optional)
              </label>
              <textarea
                v-model="newChangelog"
                class="input"
                rows="4"
                placeholder="Describe what changed in this version..."
              />
            </div>

            <div class="p-3 rounded-lg text-sm" style="background-color: var(--bg-tertiary); color: var(--text-muted);">
              <p>A new version will be created with a snapshot of the current skill content.</p>
            </div>

            <div class="flex justify-end gap-2">
              <button class="btn btn-secondary" @click="showCreateModal = false" :disabled="creating">
                Cancel
              </button>
              <button class="btn btn-primary" @click="createVersion" :disabled="creating">
                <LoadingSpinner v-if="creating" size="sm" class="mr-2" />
                Create Version
              </button>
            </div>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
