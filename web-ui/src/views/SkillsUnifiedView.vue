<script setup lang="ts">
import { ref, onMounted, watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useSkills } from '../composables/useSkills'
import { usePackages } from '../composables/usePackages'
import SkillCard from '../components/skill/SkillCard.vue'
import SearchInput from '../components/common/SearchInput.vue'
import TabPanel from '../components/common/TabPanel.vue'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import EmptyState from '../components/common/EmptyState.vue'
import StatusBadge from '../components/common/StatusBadge.vue'
import BaseModal from '../components/common/BaseModal.vue'
import RegistriesModal from '../components/skill/RegistriesModal.vue'
import type { RegistrySkill } from '../types/package'

const router = useRouter()
const route = useRoute()

// Skills composable (local skills)
const { filteredSkills, loading: skillsLoading, error: skillsError, fetchSkills, deleteSkill } = useSkills()

// Packages composable (registry/installed)
const {
  installed,
  searchResults,
  loading: packagesLoading,
  searching,
  upgrading,
  error: packagesError,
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
  clearInstallProgress,
} = usePackages()

// Tab state
const activeTab = ref('local')
const tabs = [
  { id: 'local', label: 'My Skills' },
  { id: 'registry', label: 'Registry' },
  { id: 'installed', label: 'Installed' },
]

// Search state
const registrySearchQuery = ref('')
const verifiedOnly = ref(false)

// Modal states
const deleteModalOpen = ref(false)
const skillToDelete = ref<string | null>(null)
const deleting = ref(false)
const showInstallModal = ref(false)
const confirmUninstall = ref<string | null>(null)
const showRegistriesModal = ref(false)

// Initialize from URL query param
onMounted(async () => {
  const tabParam = route.query.tab as string
  if (tabParam && ['local', 'registry', 'installed'].includes(tabParam)) {
    activeTab.value = tabParam
  }

  // Load data
  await Promise.all([
    fetchSkills(),
    loadInstalled(),
    loadRegistries(),
  ])
})

// Update URL when tab changes
watch(activeTab, (newTab) => {
  router.replace({ query: { ...route.query, tab: newTab } })
})

// Local skills handlers
function handleView(name: string) {
  router.push(`/skills/${name}`)
}

function handleEdit(name: string) {
  router.push(`/skills/${name}/edit`)
}

function handleDeleteClick(name: string) {
  skillToDelete.value = name
  deleteModalOpen.value = true
}

async function confirmDelete() {
  if (!skillToDelete.value) return
  deleting.value = true
  const success = await deleteSkill(skillToDelete.value)
  deleting.value = false
  if (success) {
    deleteModalOpen.value = false
    skillToDelete.value = null
  }
}

// Registry handlers
async function handleRegistrySearch(query: string) {
  if (query.trim()) {
    await search(query, verifiedOnly.value)
  }
}

async function handleInstall(pkg: RegistrySkill) {
  showInstallModal.value = true
  await installPackage(pkg.name, pkg.version)
}

// Installed handlers
async function handleUninstall(name: string) {
  confirmUninstall.value = null
  await uninstall(name)
}

async function handleUpgradeAll() {
  await upgrade()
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
      <div>
        <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Skills</h1>
        <p class="mt-1 text-sm" style="color: var(--text-muted);">Manage local skills, browse registry, and view installed packages</p>
      </div>
      <div class="flex items-center gap-2">
        <button
          class="btn btn-secondary flex items-center gap-2"
          @click="showRegistriesModal = true"
          title="Manage Registries"
        >
          <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor">
            <path stroke-linecap="round" stroke-linejoin="round" d="M9.594 3.94c.09-.542.56-.94 1.11-.94h2.593c.55 0 1.02.398 1.11.94l.213 1.281c.063.374.313.686.645.87.074.04.147.083.22.127.325.196.72.257 1.075.124l1.217-.456a1.125 1.125 0 0 1 1.37.49l1.296 2.247a1.125 1.125 0 0 1-.26 1.431l-1.003.827c-.293.241-.438.613-.43.992a7.723 7.723 0 0 1 0 .255c-.008.378.137.75.43.991l1.004.827c.424.35.534.955.26 1.43l-1.298 2.247a1.125 1.125 0 0 1-1.369.491l-1.217-.456c-.355-.133-.75-.072-1.076.124a6.47 6.47 0 0 1-.22.128c-.331.183-.581.495-.644.869l-.213 1.281c-.09.543-.56.94-1.11.94h-2.594c-.55 0-1.019-.398-1.11-.94l-.213-1.281c-.062-.374-.312-.686-.644-.87a6.52 6.52 0 0 1-.22-.127c-.325-.196-.72-.257-1.076-.124l-1.217.456a1.125 1.125 0 0 1-1.369-.49l-1.297-2.247a1.125 1.125 0 0 1 .26-1.431l1.004-.827c.292-.24.437-.613.43-.991a6.932 6.932 0 0 1 0-.255c.007-.38-.138-.751-.43-.992l-1.004-.827a1.125 1.125 0 0 1-.26-1.43l1.297-2.247a1.125 1.125 0 0 1 1.37-.491l1.216.456c.356.133.751.072 1.076-.124.072-.044.146-.086.22-.128.332-.183.582-.495.644-.869l.214-1.28Z" />
            <path stroke-linecap="round" stroke-linejoin="round" d="M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z" />
          </svg>
          Registries
        </button>
        <router-link to="/skills/new" class="btn btn-primary">
          Create Skill
        </router-link>
      </div>
    </div>

    <!-- Error Banners -->
    <div v-if="skillsError" class="mb-4 p-3 rounded-lg" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3);">
      <p class="text-sm" style="color: #ef4444;">{{ skillsError }}</p>
    </div>
    <div v-if="packagesError" class="mb-4 p-3 rounded-lg" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3);">
      <p class="text-sm" style="color: #ef4444;">{{ packagesError }}</p>
    </div>

    <TabPanel :tabs="tabs" v-model="activeTab">
      <template #default="{ activeTab: currentTab }">

        <!-- My Skills Tab (Local) -->
        <div v-if="currentTab === 'local'">
          <LoadingSpinner v-if="skillsLoading && filteredSkills.length === 0" />

          <EmptyState
            v-else-if="filteredSkills.length === 0"
            title="No local skills found"
            description="Get started by creating your first skill."
          >
            <router-link to="/skills/new" class="btn btn-primary">
              Create Skill
            </router-link>
          </EmptyState>

          <div v-else class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            <SkillCard
              v-for="skill in filteredSkills"
              :key="skill.name"
              :skill="skill"
              @view="handleView"
              @edit="handleEdit"
              @delete="handleDeleteClick"
            />
          </div>
        </div>

        <!-- Registry Tab (Browse skills.sh) -->
        <div v-if="currentTab === 'registry'">
          <div class="mb-4 flex flex-col gap-3">
            <SearchInput
              v-model="registrySearchQuery"
              placeholder="Search skills.sh registry..."
              :debounce="400"
              :loading="searching"
              @search="handleRegistrySearch"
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
                  v-for="tag in (pkg.tags || []).slice(0, 4)"
                  :key="tag"
                  class="text-xs px-1.5 py-0.5 rounded"
                  style="background-color: var(--bg-tertiary); color: var(--text-muted);"
                >{{ tag }}</span>
              </div>
              <div class="flex items-center justify-between mt-2 pt-2" style="border-top: 1px solid var(--border-color);">
                <div class="flex items-center gap-3 text-xs" style="color: var(--text-muted);">
                  <span v-if="pkg.author">{{ pkg.author }}</span>
                  <span v-if="pkg.downloads">{{ pkg.downloads.toLocaleString() }} installs</span>
                </div>
                <button
                  class="btn btn-primary text-xs px-3 py-1"
                  :disabled="packagesLoading"
                  @click="handleInstall(pkg)"
                >
                  Install
                </button>
              </div>
            </div>
          </div>

          <EmptyState
            v-else-if="registrySearchQuery && !searching"
            title="No packages found"
            description="Try a different search term or adjust filters."
          />

          <EmptyState
            v-else
            title="Search for skills"
            description="Enter a search term to browse available skills from skills.sh registry."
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

          <LoadingSpinner v-if="packagesLoading && installed.length === 0" />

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
            description="Browse the registry tab to find and install packages."
          />
        </div>
      </template>
    </TabPanel>

    <!-- Delete confirmation modal -->
    <BaseModal
      :open="deleteModalOpen"
      title="Delete Skill"
      @close="deleteModalOpen = false"
    >
      <p class="text-sm" style="color: var(--text-muted);">
        Are you sure you want to delete <strong style="color: var(--text-primary);">{{ skillToDelete }}</strong>?
        This action cannot be undone.
      </p>
      <template #footer>
        <div class="flex justify-end space-x-3">
          <button class="btn btn-secondary" @click="deleteModalOpen = false">Cancel</button>
          <button class="btn btn-danger" :disabled="deleting" @click="confirmDelete">
            <LoadingSpinner v-if="deleting" size="sm" class="mr-2" />
            Delete
          </button>
        </div>
      </template>
    </BaseModal>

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

    <!-- Registries Modal -->
    <RegistriesModal
      :open="showRegistriesModal"
      @close="showRegistriesModal = false"
    />
  </div>
</template>
