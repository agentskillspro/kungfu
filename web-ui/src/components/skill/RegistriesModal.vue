<script setup lang="ts">
import { ref, onMounted } from 'vue'
import BaseModal from '../common/BaseModal.vue'
import LoadingSpinner from '../common/LoadingSpinner.vue'
import EmptyState from '../common/EmptyState.vue'
import { usePackages } from '../../composables/usePackages'

defineProps<{
  open: boolean
}>()

const emit = defineEmits<{
  (e: 'close'): void
}>()

const {
  registries,
  loading,
  updatingRegistries,
  loadRegistries,
  addRegistry,
  removeRegistry,
  updateRegistries,
  updateSingleRegistry,
} = usePackages()

const showAddForm = ref(false)
const newRegistry = ref({
  name: '',
  url: '',
  registry_type: 'standard' as 'standard' | 'github',
  github_repo: '',
  branch: 'main',
  priority: 50,
})

onMounted(async () => {
  await loadRegistries()
})

async function handleAddRegistry() {
  const payload: any = {
    name: newRegistry.value.name,
    url: newRegistry.value.url,
    registry_type: newRegistry.value.registry_type,
    priority: newRegistry.value.priority,
  }
  if (newRegistry.value.registry_type === 'github') {
    payload.github_repo = newRegistry.value.github_repo
    payload.branch = newRegistry.value.branch
  }
  await addRegistry(payload)
  showAddForm.value = false
  resetForm()
}

async function handleRemoveRegistry(name: string) {
  await removeRegistry(name)
}

async function handleSyncRegistry(name: string) {
  await updateSingleRegistry(name)
  await loadRegistries()
}

async function handleUpdateAll() {
  await updateRegistries()
  await loadRegistries()
}

function resetForm() {
  newRegistry.value = {
    name: '',
    url: '',
    registry_type: 'standard',
    github_repo: '',
    branch: 'main',
    priority: 50,
  }
}

function formatDate(dateStr: string): string {
  try {
    return new Date(dateStr).toLocaleDateString()
  } catch {
    return dateStr
  }
}
</script>

<template>
  <BaseModal :open="open" title="Manage Registries" @close="emit('close')">
    <div class="min-h-[300px]">
      <!-- Header Actions -->
      <div class="flex items-center justify-between mb-4">
        <span class="text-sm" style="color: var(--text-secondary);">{{ registries.length }} registries configured</span>
        <div class="flex items-center gap-2">
          <button
            class="btn btn-secondary text-sm"
            :disabled="updatingRegistries"
            @click="handleUpdateAll"
          >
            {{ updatingRegistries ? 'Updating...' : 'Sync All' }}
          </button>
          <button
            class="btn btn-primary text-sm"
            @click="showAddForm = !showAddForm"
          >
            {{ showAddForm ? 'Cancel' : 'Add Registry' }}
          </button>
        </div>
      </div>

      <!-- Add Registry Form -->
      <div v-if="showAddForm" class="mb-4 p-4 rounded-lg" style="background-color: var(--bg-secondary); border: 1px solid var(--border-color);">
        <h4 class="text-sm font-medium mb-3" style="color: var(--text-primary);">Add New Registry</h4>
        <form @submit.prevent="handleAddRegistry" class="flex flex-col gap-3">
          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="block text-xs font-medium mb-1" style="color: var(--text-secondary);">Name</label>
              <input v-model="newRegistry.name" type="text" class="input w-full text-sm" placeholder="my-registry" required />
            </div>
            <div>
              <label class="block text-xs font-medium mb-1" style="color: var(--text-secondary);">Type</label>
              <select v-model="newRegistry.registry_type" class="input w-full text-sm">
                <option value="standard">Standard</option>
                <option value="github">GitHub</option>
              </select>
            </div>
          </div>
          <div>
            <label class="block text-xs font-medium mb-1" style="color: var(--text-secondary);">URL</label>
            <input v-model="newRegistry.url" type="text" class="input w-full text-sm" placeholder="https://registry.example.com" required />
          </div>
          <div v-if="newRegistry.registry_type === 'github'" class="grid grid-cols-2 gap-3">
            <div>
              <label class="block text-xs font-medium mb-1" style="color: var(--text-secondary);">GitHub Repo</label>
              <input v-model="newRegistry.github_repo" type="text" class="input w-full text-sm" placeholder="owner/repo" />
            </div>
            <div>
              <label class="block text-xs font-medium mb-1" style="color: var(--text-secondary);">Branch</label>
              <input v-model="newRegistry.branch" type="text" class="input w-full text-sm" placeholder="main" />
            </div>
          </div>
          <div class="w-32">
            <label class="block text-xs font-medium mb-1" style="color: var(--text-secondary);">Priority</label>
            <input v-model.number="newRegistry.priority" type="number" class="input w-full text-sm" min="0" max="100" />
          </div>
          <div class="flex justify-end">
            <button
              type="submit"
              class="btn btn-primary text-sm"
              :disabled="!newRegistry.name || !newRegistry.url"
            >
              Add Registry
            </button>
          </div>
        </form>
      </div>

      <!-- Registry List -->
      <LoadingSpinner v-if="registries.length === 0 && loading" />

      <div v-else-if="registries.length > 0" class="flex flex-col gap-2">
        <div
          v-for="reg in registries"
          :key="reg.name"
          class="p-3 rounded-lg flex items-center justify-between"
          style="background-color: var(--bg-secondary); border: 1px solid var(--border-color);"
        >
          <div>
            <div class="flex items-center gap-2">
              <span class="font-medium text-sm" style="color: var(--text-primary);">{{ reg.name }}</span>
              <span class="text-xs px-1.5 py-0.5 rounded" style="background-color: var(--bg-tertiary); color: var(--text-muted);">{{ reg.registry_type }}</span>
              <span v-if="!reg.enabled" class="text-xs px-1.5 py-0.5 rounded" style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444;">disabled</span>
            </div>
            <div class="flex items-center gap-3 mt-1 text-xs" style="color: var(--text-muted);">
              <span class="truncate max-w-[200px]">{{ reg.url }}</span>
              <span>priority: {{ reg.priority }}</span>
              <span v-if="reg.last_sync">synced: {{ formatDate(reg.last_sync) }}</span>
            </div>
          </div>
          <div class="flex items-center gap-2">
            <button
              class="btn btn-secondary text-xs px-2 py-1"
              @click="handleSyncRegistry(reg.name)"
            >
              Sync
            </button>
            <button
              class="btn text-xs px-2 py-1"
              style="color: #ef4444; border: 1px solid rgba(239, 68, 68, 0.3);"
              @click="handleRemoveRegistry(reg.name)"
            >
              Remove
            </button>
          </div>
        </div>
      </div>

      <EmptyState
        v-else
        title="No registries configured"
        description="Add a registry to start browsing and installing packages."
      />
    </div>

    <template #footer>
      <div class="flex justify-end">
        <button class="btn btn-secondary" @click="emit('close')">Close</button>
      </div>
    </template>
  </BaseModal>
</template>
