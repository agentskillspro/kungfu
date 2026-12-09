import { apiClient } from './client'
import type { ServerAuditEntry } from '../types/audit'

interface AuditResponse {
  entries: ServerAuditEntry[]
}

export const auditApi = {
  // Get recent audit entries
  async recent(limit: number = 50): Promise<ServerAuditEntry[]> {
    const response = await apiClient.get<AuditResponse>('/v1/audit/recent', { limit: String(limit) })
    return response.entries
  },
}
