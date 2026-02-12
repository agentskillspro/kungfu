// Package Manager Types

export type RegistryType = 'standard' | 'github'

export interface RegistryInfo {
  name: string
  url: string
  registry_type: RegistryType
  enabled: boolean
  priority: number
  last_sync?: string
}

export interface RegistrySkill {
  name: string
  version: string
  description: string
  author?: string
  license?: string
  checksum: string
  download_url: string
  downloads: number
  published_at: string
  tags: string[]
  dependencies: string[]
  verified: boolean
  verified_at?: string
  verified_by?: string
  source_registry?: string
  source_repo?: string
}

export interface InstalledSkill {
  name: string
  version: string
  installed_at: string
  pinned: boolean
  source_registry?: string
}

export interface InstallOptions {
  scan_on_install?: boolean
  version?: string
}

export interface InstallResult {
  success: boolean
  name: string
  version: string
  already_installed: boolean
  scan_result?: import('./security').ScanResult
}

export interface AddRegistryPayload {
  name: string
  url: string
  registry_type: RegistryType
  github_repo?: string
  branch?: string
  priority?: number
}

export interface UpdateRegistryResult {
  success: boolean
  skills_count: number
}

export interface UpdateAllRegistriesResult {
  success: boolean
  skills_count: number
  registries_updated: number
}

export interface DependencyInfo {
  dependencies: string[]
  missing: string[]
}

export interface UpgradeResult {
  success: boolean
  upgraded: { name: string; version: string; already_installed: boolean }[]
}

export interface InstallRequestPayload {
  name: string
  version?: string
  scan_after_install?: boolean
  install_deps?: boolean
}
