import { ref } from 'vue'
import { dashboardApi } from '../api/dashboard'
import type { DashboardStats } from '../types/dashboard'

// Global state for dashboard
const stats = ref<DashboardStats | null>(null)
const loading = ref(false)
const error = ref<string | null>(null)

export function useDashboard() {
  // Load dashboard stats
  async function loadStats() {
    loading.value = true
    error.value = null
    try {
      stats.value = await dashboardApi.getStats()
    } catch (e) {
      error.value = 'Failed to load dashboard stats'
      console.error('Error loading dashboard stats:', e)
    } finally {
      loading.value = false
    }
  }

  return {
    // State
    stats,
    loading,
    error,
    // Actions
    loadStats,
  }
}
