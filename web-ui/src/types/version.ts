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
