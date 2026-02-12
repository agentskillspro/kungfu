import { apiClient } from './client'
import type { AuditEntry } from '../types/audit'

interface AuditResponse {
  entries: AuditEntry[]
}

export const auditApi = {
  // Get recent audit entries
  async recent(limit: number = 50): Promise<AuditEntry[]> {
    const response = await apiClient.get<AuditResponse>('/v1/audit/recent', { limit: String(limit) })
    return response.entries
  },
}
