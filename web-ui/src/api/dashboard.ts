import { apiClient } from './client'
import type { DashboardStats } from '../types/dashboard'

export const dashboardApi = {
  // Get dashboard statistics
  async getStats(): Promise<DashboardStats> {
    return apiClient.get<DashboardStats>('/v1/dashboard/stats')
  },
}
