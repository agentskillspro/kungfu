import { apiClient } from './client'
import type {
  RegistryInfo,
  RegistrySkill,
  InstalledSkill,
  InstallResult,
  AddRegistryPayload,
  UpdateRegistryResult,
  UpdateAllRegistriesResult,
  DependencyInfo,
  UpgradeResult,
  InstallRequestPayload,
} from '../types/package'

interface InstalledPackagesResponse {
  packages: InstalledSkill[]
}

interface SearchPackagesResponse {
  results: RegistrySkill[]
}

interface RegistriesResponse {
  registries: RegistryInfo[]
}

export const packagesApi = {
  // Registry operations
  async listRegistries(): Promise<RegistryInfo[]> {
    const response = await apiClient.get<RegistriesResponse>('/v1/registries')
    return response.registries
  },

  async addRegistry(payload: AddRegistryPayload): Promise<{ success: boolean; name: string }> {
    return apiClient.post('/v1/registries', payload)
  },

  async removeRegistry(name: string): Promise<{ success: boolean }> {
    return apiClient.delete(`/v1/registries/${encodeURIComponent(name)}`)
  },

  async updateRegistry(name: string): Promise<UpdateRegistryResult> {
    return apiClient.post(`/v1/registries/${encodeURIComponent(name)}/update`, {})
  },

  async updateAllRegistries(): Promise<UpdateAllRegistriesResult> {
    return apiClient.post('/v1/registries/update', {})
  },

  // Search operations
  async search(
    query: string,
    options?: { verified_only?: boolean }
  ): Promise<RegistrySkill[]> {
    const params: Record<string, string> = { q: query }
    if (options?.verified_only) params.verified_only = 'true'
    const response = await apiClient.get<SearchPackagesResponse>('/v1/packages/search', params)
    return response.results
  },

  // Install/uninstall operations
  async install(payload: InstallRequestPayload): Promise<InstallResult> {
    return apiClient.post('/v1/packages/install', payload)
  },

  async uninstall(name: string): Promise<{ success: boolean }> {
    return apiClient.post(`/v1/packages/${encodeURIComponent(name)}/uninstall`, {})
  },

  // Pin/unpin
  async pinPackage(name: string): Promise<{ success: boolean }> {
    return apiClient.post(`/v1/packages/${encodeURIComponent(name)}/pin`, {})
  },

  async unpinPackage(name: string): Promise<{ success: boolean }> {
    return apiClient.post(`/v1/packages/${encodeURIComponent(name)}/unpin`, {})
  },

  // Upgrade
  async upgradePackages(name?: string): Promise<UpgradeResult> {
    return apiClient.post('/v1/packages/upgrade', { name })
  },

  // Dependencies
  async getDependencies(name: string): Promise<DependencyInfo> {
    return apiClient.get(`/v1/packages/${encodeURIComponent(name)}/dependencies`)
  },

  // Installed packages
  async listInstalled(): Promise<InstalledSkill[]> {
    const response = await apiClient.get<InstalledPackagesResponse>('/v1/packages/installed')
    return response.packages
  },
}
