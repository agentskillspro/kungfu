<script setup lang="ts">
import { onMounted } from 'vue'
import { useDashboard } from '../composables/useDashboard'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'

const { stats, loading, error, loadStats } = useDashboard()

onMounted(() => {
  loadStats()
})
</script>

<template>
  <div>
    <h1 class="text-2xl font-bold mb-6" style="color: var(--text-primary);">Dashboard</h1>

    <!-- Error -->
    <div
      v-if="error"
      class="mb-4 rounded-lg p-3 text-sm"
      style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444;"
    >
      {{ error }}
    </div>

    <div v-if="loading" class="py-12">
      <LoadingSpinner size="lg" />
    </div>

    <div v-else-if="stats">
      <!-- Stats Grid -->
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4 mb-8">
        <!-- Total Skills -->
        <div class="card">
          <div class="card-body">
            <div class="flex items-center justify-between">
              <div>
                <p class="text-sm" style="color: var(--text-muted);">Total Skills</p>
                <p class="text-3xl font-bold" style="color: var(--text-primary);">{{ stats.skills.total }}</p>
              </div>
              <div class="w-12 h-12 rounded-lg flex items-center justify-center" style="background-color: rgba(59, 130, 246, 0.1);">
                <svg class="w-6 h-6" style="color: #3b82f6;" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z" />
                </svg>
              </div>
            </div>
          </div>
        </div>

        <!-- Agent Directories -->
        <div class="card">
          <div class="card-body">
            <div class="flex items-center justify-between">
              <div>
                <p class="text-sm" style="color: var(--text-muted);">Agent Directories</p>
                <p class="text-3xl font-bold" style="color: var(--text-primary);">{{ stats.agents.total }}</p>
                <p class="text-xs mt-1" style="color: var(--text-muted);">{{ stats.agents.total_skills }} discovered skills</p>
              </div>
              <div class="w-12 h-12 rounded-lg flex items-center justify-center" style="background-color: rgba(139, 92, 246, 0.1);">
                <svg class="w-6 h-6" style="color: #8b5cf6;" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
                </svg>
              </div>
            </div>
          </div>
        </div>

        <!-- Installed Packages -->
        <div class="card">
          <div class="card-body">
            <div class="flex items-center justify-between">
              <div>
                <p class="text-sm" style="color: var(--text-muted);">Installed Packages</p>
                <p class="text-3xl font-bold" style="color: var(--text-primary);">{{ stats.packages.installed }}</p>
              </div>
              <div class="w-12 h-12 rounded-lg flex items-center justify-center" style="background-color: rgba(34, 197, 94, 0.1);">
                <svg class="w-6 h-6" style="color: #22c55e;" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 7l-8-4-8 4m16 0l-8 4m8-4v10l-8 4m0-10L4 7m8 4v10M4 7v10l8 4" />
                </svg>
              </div>
            </div>
          </div>
        </div>

        <!-- Security Status -->
        <div class="card">
          <div class="card-body">
            <div class="flex items-center justify-between">
              <div>
                <p class="text-sm" style="color: var(--text-muted);">Security</p>
                <div class="flex items-center gap-2 mt-1">
                  <span class="text-lg font-bold" style="color: #22c55e;">{{ stats.security.scans }}</span>
                  <span class="text-sm" style="color: var(--text-muted);">scans</span>
                  <span v-if="stats.security.critical > 0" class="badge badge-red">{{ stats.security.critical }} critical</span>
                </div>
              </div>
              <div
                class="w-12 h-12 rounded-lg flex items-center justify-center"
                :style="{ backgroundColor: stats.security.critical > 0 ? 'rgba(239, 68, 68, 0.1)' : 'rgba(34, 197, 94, 0.1)' }"
              >
                <svg
                  class="w-6 h-6"
                  :style="{ color: stats.security.critical > 0 ? '#ef4444' : '#22c55e' }"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12.75L11.25 15 15 9.75m-3-7.036A11.959 11.959 0 013.598 6 11.99 11.99 0 003 9.749c0 5.592 3.824 10.29 9 11.623 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.571-.598-3.751h-.152c-3.196 0-6.1-1.248-8.25-3.285z" />
                </svg>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Quick Actions -->
      <div class="card mb-8">
        <div class="card-header">Quick Actions</div>
        <div class="card-body">
          <div class="flex flex-wrap gap-3">
            <router-link to="/skills/new" class="btn btn-primary">
              <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
              </svg>
              Create Skill
            </router-link>
            <router-link to="/agents" class="btn btn-secondary">
              <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
              </svg>
              Discover Skills
            </router-link>
            <router-link to="/skills?tab=registry" class="btn btn-secondary">
              <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 7l-8-4-8 4m16 0l-8 4m8-4v10l-8 4m0-10L4 7m8 4v10M4 7v10l8 4" />
              </svg>
              Browse Registry
            </router-link>
            <router-link to="/audit" class="btn btn-secondary">
              <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12h3.75M9 15h3.75M9 18h3.75m3 .75H18a2.25 2.25 0 002.25-2.25V6.108c0-1.135-.845-2.098-1.976-2.192a48.424 48.424 0 00-1.123-.08m-5.801 0c-.065.21-.1.433-.1.664 0 .414.336.75.75.75h4.5a.75.75 0 00.75-.75 2.25 2.25 0 00-.1-.664m-5.8 0A2.251 2.251 0 0113.5 2.25H15c1.012 0 1.867.668 2.15 1.586m-5.8 0c-.376.023-.75.05-1.124.08C9.095 4.01 8.25 4.973 8.25 6.108V8.25m0 0H4.875c-.621 0-1.125.504-1.125 1.125v11.25c0 .621.504 1.125 1.125 1.125h9.75c.621 0 1.125-.504 1.125-1.125V9.375c0-.621-.504-1.125-1.125-1.125H8.25z" />
              </svg>
              View Audit Log
            </router-link>
          </div>
        </div>
      </div>

      <!-- Agent Directories -->
      <div v-if="stats.agents.directories.length > 0" class="card">
        <div class="card-header">Configured Agent Directories</div>
        <div class="card-body">
          <div class="flex flex-wrap gap-2">
            <span
              v-for="dir in stats.agents.directories"
              :key="dir"
              class="badge badge-blue"
            >
              {{ dir }}
            </span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
