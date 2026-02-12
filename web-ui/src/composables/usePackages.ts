import { ref, computed } from 'vue'
import { packagesApi } from '../api/packages'
import type { InstalledSkill, RegistrySkill, RegistryInfo, AddRegistryPayload } from '../types/package'

// Global state
const installed = ref<InstalledSkill[]>([])
const searchResults = ref<RegistrySkill[]>([])
const registries = ref<RegistryInfo[]>([])
const loading = ref(false)
const searching = ref(false)
const upgrading = ref(false)
const updatingRegistries = ref(false)
const error = ref<string | null>(null)
const scanOnInstall = ref(true)
const installProgress = ref<{
  name: string
  status: 'installing' | 'scanning' | 'done' | 'error'
  scan_result?: any
  error?: string
} | null>(null)

export function usePackages() {
  const installedCount = computed(() => installed.value.length)
  const pinnedCount = computed(() => installed.value.filter(p => p.pinned).length)

  async function loadInstalled() {
    loading.value = true
    error.value = null
    try {
      installed.value = await packagesApi.listInstalled()
    } catch (e: any) {
      error.value = e.message || 'Failed to load installed packages'
    } finally {
      loading.value = false
    }
  }

  async function loadRegistries() {
    error.value = null
    try {
      registries.value = await packagesApi.listRegistries()
    } catch (e: any) {
      error.value = e.message || 'Failed to load registries'
    }
  }

  async function search(query: string, verifiedOnly: boolean = false) {
    searching.value = true
    error.value = null
    try {
      searchResults.value = await packagesApi.search(query, { verified_only: verifiedOnly })
    } catch (e: any) {
      error.value = e.message || 'Search failed'
    } finally {
      searching.value = false
    }
  }

  async function installPackage(name: string, version?: string) {
    loading.value = true
    error.value = null
    installProgress.value = { name, status: 'installing' }
    try {
      const result = await packagesApi.install({
        name,
        version,
        scan_after_install: scanOnInstall.value,
        install_deps: true,
      })
      installProgress.value = {
        name,
        status: 'done',
        scan_result: result.scan_result,
      }
      await loadInstalled()
      return result
    } catch (e: any) {
      installProgress.value = { name, status: 'error', error: e.message }
      error.value = e.message || 'Failed to install package'
      throw e
    } finally {
      loading.value = false
    }
  }

  async function uninstall(name: string) {
    loading.value = true
    error.value = null
    try {
      await packagesApi.uninstall(name)
      await loadInstalled()
    } catch (e: any) {
      error.value = e.message || 'Failed to uninstall package'
      throw e
    } finally {
      loading.value = false
    }
  }

  async function pin(name: string) {
    error.value = null
    try {
      await packagesApi.pinPackage(name)
      await loadInstalled()
    } catch (e: any) {
      error.value = e.message || 'Failed to pin package'
    }
  }

  async function unpin(name: string) {
    error.value = null
    try {
      await packagesApi.unpinPackage(name)
      await loadInstalled()
    } catch (e: any) {
      error.value = e.message || 'Failed to unpin package'
    }
  }

  async function upgrade(name?: string) {
    upgrading.value = true
    error.value = null
    try {
      const result = await packagesApi.upgradePackages(name)
      await loadInstalled()
      return result.upgraded
    } catch (e: any) {
      error.value = e.message || 'Failed to upgrade packages'
    } finally {
      upgrading.value = false
    }
  }

  async function addRegistry(payload: AddRegistryPayload) {
    error.value = null
    try {
      await packagesApi.addRegistry(payload)
      await loadRegistries()
    } catch (e: any) {
      error.value = e.message || 'Failed to add registry'
      throw e
    }
  }

  async function removeRegistry(name: string) {
    error.value = null
    try {
      await packagesApi.removeRegistry(name)
      await loadRegistries()
    } catch (e: any) {
      error.value = e.message || 'Failed to remove registry'
      throw e
    }
  }

  async function updateRegistries() {
    updatingRegistries.value = true
    error.value = null
    try {
      const result = await packagesApi.updateAllRegistries()
      await loadRegistries()
      return result
    } catch (e: any) {
      error.value = e.message || 'Failed to update registries'
    } finally {
      updatingRegistries.value = false
    }
  }

  async function updateSingleRegistry(name: string) {
    error.value = null
    try {
      return await packagesApi.updateRegistry(name)
    } catch (e: any) {
      error.value = e.message || `Failed to update registry ${name}`
    }
  }

  function clearSearch() {
    searchResults.value = []
  }

  function clearInstallProgress() {
    installProgress.value = null
  }

  return {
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
    clearSearch,
    clearInstallProgress,
  }
}
