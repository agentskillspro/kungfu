import { apiClient } from './client'
import type { SkillVersion, CreateVersionRequest, RollbackResult } from '../types/version'

export const versionsApi = {
  // List versions for a skill
  async list(skillName: string): Promise<SkillVersion[]> {
    return apiClient.get<SkillVersion[]>(
      `/v1/skills/${encodeURIComponent(skillName)}/versions`
    )
  },

  // Get specific version
  async get(skillName: string, version: string): Promise<SkillVersion> {
    return apiClient.get<SkillVersion>(
      `/v1/skills/${encodeURIComponent(skillName)}/versions/${encodeURIComponent(version)}`
    )
  },

  // Create new version
  async create(skillName: string, request: CreateVersionRequest): Promise<SkillVersion> {
    return apiClient.post(
      `/v1/skills/${encodeURIComponent(skillName)}/versions`,
      request
    )
  },

  // Delete version
  async delete(skillName: string, version: string): Promise<{ deleted: boolean }> {
    return apiClient.delete(
      `/v1/skills/${encodeURIComponent(skillName)}/versions/${encodeURIComponent(version)}`
    )
  },

  // Rollback to version
  async rollback(skillName: string, version: string): Promise<RollbackResult> {
    return apiClient.post(
      `/v1/skills/${encodeURIComponent(skillName)}/versions/${encodeURIComponent(version)}/rollback`
    )
  },
}
