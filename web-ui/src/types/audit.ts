// Audit Log Types

export type AuditEventType =
  | 'install'
  | 'uninstall'
  | 'scan'
  | 'deep_scan'
  | 'publish'
  | 'rate'
  | 'auth_change'
  | 'execution_success'
  | 'execution_failed'
  | 'skill_not_found'
  | 'policy_denied'
  | 'resource_limit_exceeded'
  | 'skill_created'
  | 'skill_updated'
  | 'skill_deleted'
  | 'agent_created'
  | 'agent_updated'
  | 'agent_deleted'

export interface AuditEntry {
  id: number
  timestamp: string
  event_type: AuditEventType
  skill_name?: string
  skill_version?: string
  registry?: string
  user: string
  hostname: string
  success: boolean
  details: string
  duration_ms?: number
  fuel_consumed?: number
  error?: string
  client_id?: string
}

export interface AuditFilter {
  skill_name?: string
  event_type?: AuditEventType
  start_date?: string
  end_date?: string
  success?: boolean
  limit?: number
}

export type AuditExportFormat = 'json' | 'csv'
