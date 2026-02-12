import { ref, computed } from 'vue'
import { securityApi } from '../api/security'
import type { ScanResult, SecuritySummary, ScanAllResponse } from '../types/security'

// Global state
const scanResults = ref<ScanResult[]>([])
const summary = ref<SecuritySummary | null>(null)
const skillHistory = ref<Record<string, ScanResult[]>>({})
const loading = ref(false)
const scanning = ref(false)
const scanningAll = ref(false)
const error = ref<string | null>(null)

export function useSecurity() {
  const totalScans = computed(() => scanResults.value.length)
  const cleanCount = computed(() => summary.value?.clean ?? 0)
  const warningCount = computed(() => summary.value?.warning ?? 0)
  const criticalCount = computed(() => summary.value?.critical ?? 0)
  const notScannedCount = computed(() => summary.value?.not_scanned ?? 0)

  async function loadSummary() {
    try {
      summary.value = await securityApi.getSummary()
    } catch (e: any) {
      console.error('Error loading security summary:', e)
    }
  }

  async function loadResults() {
    loading.value = true
    error.value = null
    try {
      scanResults.value = await securityApi.getResults()
    } catch (e: any) {
      error.value = e.message || 'Failed to load scan results'
    } finally {
      loading.value = false
    }
  }

  async function scanSkill(skillName: string): Promise<ScanResult | null> {
    scanning.value = true
    error.value = null
    try {
      const result = await securityApi.scan(skillName)
      const idx = scanResults.value.findIndex(r => r.skill_name === skillName)
      if (idx >= 0) {
        scanResults.value[idx] = result
      } else {
        scanResults.value.push(result)
      }
      await loadSummary()
      return result
    } catch (e: any) {
      error.value = e.message || `Scan failed for ${skillName}`
      return null
    } finally {
      scanning.value = false
    }
  }

  async function scanAll(): Promise<ScanAllResponse | null> {
    scanningAll.value = true
    error.value = null
    try {
      const response = await securityApi.scanAll()
      await Promise.all([loadResults(), loadSummary()])
      return response
    } catch (e: any) {
      error.value = e.message || 'Scan all failed'
      return null
    } finally {
      scanningAll.value = false
    }
  }

  async function loadSkillHistory(skillName: string) {
    try {
      const results = await securityApi.getSkillHistory(skillName)
      skillHistory.value[skillName] = results
    } catch (e: any) {
      console.error(`Failed to load history for ${skillName}:`, e)
    }
  }

  function getResultForSkill(skillName: string): ScanResult | undefined {
    return scanResults.value.find(r => r.skill_name === skillName)
  }

  return {
    scanResults,
    summary,
    skillHistory,
    loading,
    scanning,
    scanningAll,
    error,
    totalScans,
    cleanCount,
    warningCount,
    criticalCount,
    notScannedCount,
    loadSummary,
    loadResults,
    scanSkill,
    scanAll,
    loadSkillHistory,
    getResultForSkill,
  }
}
