// Version Management Types

export interface SkillVersion {
  skill_name: string
  version: string
  content_hash: string
  created_at: string
  changelog?: string
}

export interface CreateVersionRequest {
  changelog?: string
}

export interface RollbackResult {
  rolled_back: boolean
  from_version?: string
  to_version?: string
}
