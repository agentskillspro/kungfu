import { ref } from 'vue'
import { auditApi } from '../api/audit'
import type { AuditEntry } from '../types/audit'

// Global state for audit
const entries = ref<AuditEntry[]>([])
const loading = ref(false)
const error = ref<string | null>(null)

export function useAudit() {
  // Load recent audit entries
  async function loadRecent(limit: number = 50) {
    loading.value = true
    error.value = null
    try {
      entries.value = await auditApi.recent(limit)
    } catch (e) {
      error.value = 'Failed to load audit log'
      console.error('Error loading audit log:', e)
    } finally {
      loading.value = false
    }
  }

  return {
    // State
    entries,
    loading,
    error,
    // Actions
    loadRecent,
  }
}
