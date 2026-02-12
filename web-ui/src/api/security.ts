import { apiClient } from './client'
import type { ScanResult, SecuritySummary, ScanAllResponse, SkillHistoryResponse } from '../types/security'

interface ScanResultsResponse {
  results: ScanResult[]
}

export const securityApi = {
  // Scan a single skill
  async scan(skillName: string): Promise<ScanResult> {
    return apiClient.post<ScanResult>('/v1/security/scan', { skill_name: skillName })
  },

  // Get latest scan results (one per skill)
  async getResults(): Promise<ScanResult[]> {
    const response = await apiClient.get<ScanResultsResponse>('/v1/security/scans')
    return response.results
  },

  // Get scan history for a specific skill
  async getSkillHistory(skillName: string): Promise<ScanResult[]> {
    const response = await apiClient.get<SkillHistoryResponse>(
      `/v1/security/scans/${encodeURIComponent(skillName)}`
    )
    return response.results
  },

  // Get aggregate security summary
  async getSummary(): Promise<SecuritySummary> {
    return apiClient.get<SecuritySummary>('/v1/security/summary')
  },

  // Scan all registered skills
  async scanAll(): Promise<ScanAllResponse> {
    return apiClient.post<ScanAllResponse>('/v1/security/scan-all', {})
  },
}
