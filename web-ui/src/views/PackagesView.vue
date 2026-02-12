<script setup lang="ts">
import { ref, onMounted } from 'vue'
import SearchInput from '../components/common/SearchInput.vue'
import TabPanel from '../components/common/TabPanel.vue'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import EmptyState from '../components/common/EmptyState.vue'
import StatusBadge from '../components/common/StatusBadge.vue'
import BaseModal from '../components/common/BaseModal.vue'
import { usePackages } from '../composables/usePackages'
import type { RegistrySkill } from '../types/package'

const {
  installed,
  searchResults,
  registries,
  loading,
  searching,
  upgrading,
  updatingRegistries,
  error,
  scanOnInstall,
  installProgress,
  installedCount,
  pinnedCount,
  loadInstalled,
  loadRegistries,
  search,
  installPackage,
  uninstall,
  pin,
  unpin,
  upgrade,
  addRegistry,
  removeRegistry,
  updateRegistries,
  updateSingleRegistry,
  clearInstallProgress,
} = usePackages()

const searchQuery = ref('')
const activeTab = ref('browse')
const verifiedOnly = ref(false)
const showAddRegistryModal = ref(false)
const showInstallModal = ref(false)
const confirmUninstall = ref<string | null>(null)

// Add registry form
const newRegistry = ref({
  name: '',
  url: '',
  registry_type: 'standard' as 'standard' | 'github',
  github_repo: '',
  branch: 'main',
  priority: 50,
})

const tabs = [
  { id: 'browse', label: 'Browse Registry' },
  { id: 'installed', label: 'Installed' },
  { id: 'registries', label: 'Registries' },
]

onMounted(async () => {
  await Promise.all([loadInstalled(), loadRegistries()])
})

async function handleSearch(query: string) {
  if (query.trim()) {
    await search(query, verifiedOnly.value)
  }
}

async function handleInstall(pkg: RegistrySkill) {
  showInstallModal.value = true
  await installPackage(pkg.name, pkg.version)
}

async function handleUninstall(name: string) {
  confirmUninstall.value = null
  await uninstall(name)
}

async function handleUpgradeAll() {
  await upgrade()
}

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
  showAddRegistryModal.value = false
  resetRegistryForm()
}

async function handleRemoveRegistry(name: string) {
  await removeRegistry(name)
}

async function handleSyncRegistry(name: string) {
  await updateSingleRegistry(name)
  await loadRegistries()
}

function resetRegistryForm() {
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

function scanStatusToBadge(status?: string): 'clean' | 'warning' | 'critical' | 'error' | 'pending' {
  if (!status) return 'pending'
  switch (status.toUpperCase()) {
    case 'CLEAN': return 'clean'
    case 'WARNING': return 'warning'
    case 'CRITICAL': return 'critical'
    case 'ERROR': return 'error'
    default: return 'pending'
  }
}
</script>

<template>
  <div>
    <div class="flex justify-between items-center mb-6">
      <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Package Manager</h1>
    </div>

    <!-- Error Banner -->
    <div v-if="error" class="mb-4 p-3 rounded-lg" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3);">
      <p class="text-sm" style="color: #ef4444;">{{ error }}</p>
    </div>

    <TabPanel :tabs="tabs" v-model="activeTab">
      <template #default="{ activeTab: currentTab }">

        <!-- Browse Registry Tab -->
        <div v-if="currentTab === 'browse'">
          <div class="mb-4 flex flex-col gap-3">
            <SearchInput
              v-model="searchQuery"
              placeholder="Search packages..."
              :debounce="400"
              :loading="searching"
              @search="handleSearch"
            />
            <div class="flex items-center gap-4">
              <label class="flex items-center gap-2 text-sm cursor-pointer" style="color: var(--text-secondary);">
                <input type="checkbox" v-model="verifiedOnly" class="rounded" />
                Verified only
              </label>
              <label class="flex items-center gap-2 text-sm cursor-pointer" style="color: var(--text-secondary);">
                <input type="checkbox" v-model="scanOnInstall" class="rounded" />
                Scan on install
              </label>
            </div>
          </div>

          <LoadingSpinner v-if="searching" />

          <div v-else-if="searchResults.length > 0" class="grid gap-4 md:grid-cols-2">
            <div
              v-for="pkg in searchResults"
              :key="pkg.name"
              class="card p-4 flex flex-col gap-2"
            >
              <div class="flex items-start justify-between">
                <div class="flex items-center gap-2">
                  <h3 class="font-semibold" style="color: var(--text-primary);">{{ pkg.name }}</h3>
                  <span v-if="pkg.verified" class="text-xs px-1.5 py-0.5 rounded" style="background-color: rgba(34, 197, 94, 0.1); color: #22c55e;">verified</span>
                </div>
                <span class="text-xs" style="color: var(--text-muted);">v{{ pkg.version }}</span>
              </div>
              <p class="text-sm flex-1" style="color: var(--text-secondary);">{{ pkg.description }}</p>
              <div class="flex flex-wrap gap-1">
                <span
                  v-for="tag in pkg.tags.slice(0, 4)"
                  :key="tag"
                  class="text-xs px-1.5 py-0.5 rounded"
                  style="background-color: var(--bg-tertiary); color: var(--text-muted);"
                >{{ tag }}</span>
              </div>
              <div class="flex items-center justify-between mt-2 pt-2" style="border-top: 1px solid var(--border-color);">
                <div class="flex items-center gap-3 text-xs" style="color: var(--text-muted);">
                  <span v-if="pkg.author">{{ pkg.author }}</span>
                  <span v-if="pkg.downloads">{{ pkg.downloads }} downloads</span>
                </div>
                <button
                  class="btn btn-primary text-xs px-3 py-1"
                  :disabled="loading"
                  @click="handleInstall(pkg)"
                >
                  Install
                </button>
              </div>
            </div>
          </div>

          <EmptyState
            v-else-if="searchQuery && !searching"
            title="No packages found"
            description="Try a different search term or adjust filters."
          />

          <EmptyState
            v-else
            title="Search for packages"
            description="Enter a search term to browse available packages from your registries."
          />
        </div>

        <!-- Installed Tab -->
        <div v-if="currentTab === 'installed'">
          <div class="flex items-center justify-between mb-4">
            <div class="flex items-center gap-4 text-sm" style="color: var(--text-secondary);">
              <span>{{ installedCount }} installed</span>
              <span v-if="pinnedCount > 0">{{ pinnedCount }} pinned</span>
            </div>
            <button
              class="btn btn-secondary text-sm"
              :disabled="upgrading || installedCount === 0"
              @click="handleUpgradeAll"
            >
              <svg v-if="upgrading" class="w-4 h-4 mr-1 animate-spin" fill="none" viewBox="0 0 24 24">
                <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"/>
                <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"/>
              </svg>
              {{ upgrading ? 'Upgrading...' : 'Upgrade All' }}
            </button>
          </div>

          <LoadingSpinner v-if="loading && installed.length === 0" />

          <div v-else-if="installed.length > 0" class="flex flex-col gap-2">
            <div
              v-for="pkg in installed"
              :key="pkg.name"
              class="card p-4 flex items-center justify-between"
            >
              <div class="flex items-center gap-3">
                <div>
                  <div class="flex items-center gap-2">
                    <span class="font-medium" style="color: var(--text-primary);">{{ pkg.name }}</span>
                    <span class="text-xs" style="color: var(--text-muted);">v{{ pkg.version }}</span>
                    <span v-if="pkg.pinned" class="text-xs px-1.5 py-0.5 rounded" style="background-color: rgba(59, 130, 246, 0.1); color: #3b82f6;">pinned</span>
                  </div>
                  <div class="flex items-center gap-2 mt-1 text-xs" style="color: var(--text-muted);">
                    <span v-if="pkg.source_registry">from {{ pkg.source_registry }}</span>
                    <span>installed {{ formatDate(pkg.installed_at) }}</span>
                  </div>
                </div>
              </div>
              <div class="flex items-center gap-2">
                <button
                  class="btn btn-secondary text-xs px-2 py-1"
                  @click="pkg.pinned ? unpin(pkg.name) : pin(pkg.name)"
                  :title="pkg.pinned ? 'Unpin version' : 'Pin version'"
                >
                  {{ pkg.pinned ? 'Unpin' : 'Pin' }}
                </button>
                <button
                  class="btn btn-secondary text-xs px-2 py-1"
                  @click="upgrade(pkg.name)"
                  :disabled="pkg.pinned"
                  title="Upgrade"
                >
                  Upgrade
                </button>
                <button
                  v-if="confirmUninstall !== pkg.name"
                  class="btn text-xs px-2 py-1"
                  style="color: #ef4444; border: 1px solid rgba(239, 68, 68, 0.3);"
                  @click="confirmUninstall = pkg.name"
                >
                  Uninstall
                </button>
                <button
                  v-else
                  class="btn text-xs px-2 py-1"
                  style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444; border: 1px solid rgba(239, 68, 68, 0.3);"
                  @click="handleUninstall(pkg.name)"
                >
                  Confirm
                </button>
              </div>
            </div>
          </div>

          <EmptyState
            v-else
            title="No packages installed"
            description="Browse the registry to find and install packages."
          />
        </div>

        <!-- Registries Tab -->
        <div v-if="currentTab === 'registries'">
          <div class="flex items-center justify-between mb-4">
            <span class="text-sm" style="color: var(--text-secondary);">{{ registries.length }} registries configured</span>
            <div class="flex items-center gap-2">
              <button
                class="btn btn-secondary text-sm"
                :disabled="updatingRegistries"
                @click="updateRegistries()"
              >
                {{ updatingRegistries ? 'Updating...' : 'Update All' }}
              </button>
              <button
                class="btn btn-primary text-sm"
                @click="showAddRegistryModal = true"
              >
                Add Registry
              </button>
            </div>
          </div>

          <LoadingSpinner v-if="registries.length === 0 && loading" />

          <div v-else-if="registries.length > 0" class="flex flex-col gap-2">
            <div
              v-for="reg in registries"
              :key="reg.name"
              class="card p-4 flex items-center justify-between"
            >
              <div>
                <div class="flex items-center gap-2">
                  <span class="font-medium" style="color: var(--text-primary);">{{ reg.name }}</span>
                  <span class="text-xs px-1.5 py-0.5 rounded" style="background-color: var(--bg-tertiary); color: var(--text-muted);">{{ reg.registry_type }}</span>
                  <span v-if="!reg.enabled" class="text-xs px-1.5 py-0.5 rounded" style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444;">disabled</span>
                </div>
                <div class="flex items-center gap-3 mt-1 text-xs" style="color: var(--text-muted);">
                  <span>{{ reg.url }}</span>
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
      </template>
    </TabPanel>

    <!-- Install Progress Modal -->
    <BaseModal :open="showInstallModal" title="Installing Package" @close="() => { showInstallModal = false; clearInstallProgress(); }">
      <div v-if="installProgress" class="flex flex-col items-center gap-4 py-4">
        <div class="flex items-center gap-3">
          <LoadingSpinner v-if="installProgress.status === 'installing' || installProgress.status === 'scanning'" size="sm" />
          <StatusBadge v-else-if="installProgress.status === 'done'" status="success" />
          <StatusBadge v-else-if="installProgress.status === 'error'" status="error" />
          <span style="color: var(--text-primary);">
            <template v-if="installProgress.status === 'installing'">Installing {{ installProgress.name }}...</template>
            <template v-else-if="installProgress.status === 'scanning'">Scanning {{ installProgress.name }}...</template>
            <template v-else-if="installProgress.status === 'done'">{{ installProgress.name }} installed successfully</template>
            <template v-else-if="installProgress.status === 'error'">Installation failed</template>
          </span>
        </div>

        <!-- Scan result if available -->
        <div v-if="installProgress.status === 'done' && installProgress.scan_result" class="w-full mt-2 p-3 rounded-lg" style="background-color: var(--bg-secondary); border: 1px solid var(--border-color);">
          <div class="flex items-center gap-2 mb-2">
            <span class="text-sm font-medium" style="color: var(--text-primary);">Security Scan Result</span>
            <StatusBadge :status="scanStatusToBadge(installProgress.scan_result.overall_status)" size="sm" />
          </div>
          <p class="text-xs" style="color: var(--text-muted);">{{ installProgress.scan_result.summary }}</p>
          <p v-if="installProgress.scan_result.issues?.length" class="text-xs mt-1" style="color: var(--text-muted);">
            {{ installProgress.scan_result.issues.length }} issue(s) found
          </p>
        </div>

        <!-- Error message -->
        <p v-if="installProgress.error" class="text-sm" style="color: #ef4444;">{{ installProgress.error }}</p>
      </div>

      <template #footer>
        <div class="flex justify-end">
          <button
            class="btn btn-secondary"
            @click="() => { showInstallModal = false; clearInstallProgress(); }"
          >
            Close
          </button>
        </div>
      </template>
    </BaseModal>

    <!-- Add Registry Modal -->
    <BaseModal :open="showAddRegistryModal" title="Add Registry" @close="showAddRegistryModal = false">
      <form @submit.prevent="handleAddRegistry" class="flex flex-col gap-4">
        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Name</label>
          <input v-model="newRegistry.name" type="text" class="input w-full" placeholder="my-registry" required />
        </div>
        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Type</label>
          <select v-model="newRegistry.registry_type" class="input w-full">
            <option value="standard">Standard</option>
            <option value="github">GitHub</option>
          </select>
        </div>
        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">URL</label>
          <input v-model="newRegistry.url" type="text" class="input w-full" placeholder="https://registry.example.com" required />
        </div>
        <div v-if="newRegistry.registry_type === 'github'">
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">GitHub Repo</label>
          <input v-model="newRegistry.github_repo" type="text" class="input w-full" placeholder="owner/repo" />
        </div>
        <div v-if="newRegistry.registry_type === 'github'">
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Branch</label>
          <input v-model="newRegistry.branch" type="text" class="input w-full" placeholder="main" />
        </div>
        <div>
          <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Priority</label>
          <input v-model.number="newRegistry.priority" type="number" class="input w-full" min="0" max="100" />
        </div>
      </form>

      <template #footer>
        <div class="flex justify-end gap-2">
          <button class="btn btn-secondary" @click="showAddRegistryModal = false">Cancel</button>
          <button
            class="btn btn-primary"
            :disabled="!newRegistry.name || !newRegistry.url"
            @click="handleAddRegistry"
          >
            Add Registry
          </button>
        </div>
      </template>
    </BaseModal>
  </div>
</template>
