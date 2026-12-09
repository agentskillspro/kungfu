import { apiClient } from './client'
import type {
  SkillMetadata,
  SkillDetails,
  FileInfo,
  CreateSkillPayload,
  UpdateContentPayload,
  ExecuteRequest,
  ExecuteResult,
  ValidationResult,
} from '../types/skill'

export const skillsApi = {
  // List all skills
  async list(): Promise<SkillMetadata[]> {
    return apiClient.get<SkillMetadata[]>('/v1/skills')
  },

  // Get skill details
  async get(name: string): Promise<SkillDetails> {
    return apiClient.get<SkillDetails>(`/v1/skills/${encodeURIComponent(name)}`)
  },

  // Get skill file content
  // (raw: SKILL.md with its frontmatter, as stored on disk)
  async getContent(skill: string, path: string = 'SKILL.md'): Promise<string> {
    return apiClient.get<string>('/v1/skills/content', { skill, path, raw: 'true' })
  },

  // List skill files
  async listFiles(name: string): Promise<FileInfo[]> {
    return apiClient.get<FileInfo[]>(`/v1/skills/${encodeURIComponent(name)}/files`)
  },

  // Create a new skill
  async create(payload: CreateSkillPayload): Promise<{ name: string; path: string; created: boolean }> {
    return apiClient.post('/v1/skills', payload)
  },

  // Delete one file from a skill
  async deleteFile(name: string, path: string): Promise<{ deleted: string }> {
    return apiClient.delete(`/v1/skills/${encodeURIComponent(name)}/files?path=${encodeURIComponent(path)}`)
  },

  // Update skill content
  async updateContent(name: string, payload: UpdateContentPayload): Promise<{ path: string; updated: boolean; bytes_written: number }> {
    return apiClient.put(`/v1/skills/${encodeURIComponent(name)}/content`, payload)
  },

  // Delete a skill
  async delete(name: string): Promise<{ name: string; deleted: boolean; files_removed: number }> {
    return apiClient.delete(`/v1/skills/${encodeURIComponent(name)}`)
  },

  // Execute a skill
  async execute(request: ExecuteRequest): Promise<ExecuteResult> {
    return apiClient.post('/v1/skills/execute', request)
  },

  // Validate a skill
  async validate(skillPath?: string, skillContent?: string): Promise<ValidationResult> {
    return apiClient.post('/v1/skills/validate', { skill_path: skillPath, skill_content: skillContent })
  },
}
