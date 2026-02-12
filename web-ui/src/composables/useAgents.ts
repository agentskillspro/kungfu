import { ref, computed } from 'vue'
import { agentsApi } from '../api/agents'
import type { AgentInfo, DiscoveredSkill, AddAgentRequest } from '../types/agent'

// Global state for agents
const agents = ref<AgentInfo[]>([])
const selectedAgent = ref<AgentInfo | null>(null)
const selectedAgentSkills = ref<DiscoveredSkill[]>([])
const loading = ref(false)
const error = ref<string | null>(null)

export function useAgents() {
  // Computed properties
  const enabledAgents = computed(() => agents.value.filter(a => a.enabled))
  const totalSkillCount = computed(() => agents.value.reduce((sum, a) => sum + a.skill_count, 0))

  // Load all agents
  async function loadAgents() {
    loading.value = true
    error.value = null
    try {
      agents.value = await agentsApi.list()
    } catch (e) {
      error.value = 'Failed to load agents'
      console.error('Error loading agents:', e)
    } finally {
      loading.value = false
    }
  }

  // Add a new agent directory
  async function addAgent(request: AddAgentRequest) {
    error.value = null
    try {
      await agentsApi.add(request)
      await loadAgents()
    } catch (e) {
      error.value = 'Failed to add agent'
      console.error('Error adding agent:', e)
      throw e
    }
  }

  // Remove an agent directory
  async function removeAgent(name: string) {
    error.value = null
    try {
      await agentsApi.remove(name)
      if (selectedAgent.value?.name === name) {
        selectedAgent.value = null
        selectedAgentSkills.value = []
      }
      await loadAgents()
    } catch (e) {
      error.value = 'Failed to remove agent'
      console.error('Error removing agent:', e)
      throw e
    }
  }

  // Load skills for a specific agent
  async function loadAgentSkills(name: string) {
    loading.value = true
    error.value = null
    try {
      selectedAgent.value = agents.value.find(a => a.name === name) ?? null
      selectedAgentSkills.value = await agentsApi.listSkills(name)
    } catch (e) {
      error.value = 'Failed to load agent skills'
      console.error('Error loading agent skills:', e)
    } finally {
      loading.value = false
    }
  }

  // Scan an agent directory
  async function scanAgent(name: string) {
    loading.value = true
    error.value = null
    try {
      selectedAgentSkills.value = await agentsApi.scan(name)
      await loadAgents() // Refresh counts
    } catch (e) {
      error.value = 'Failed to scan agent'
      console.error('Error scanning agent:', e)
    } finally {
      loading.value = false
    }
  }

  return {
    // State
    agents,
    selectedAgent,
    selectedAgentSkills,
    loading,
    error,
    // Computed
    enabledAgents,
    totalSkillCount,
    // Actions
    loadAgents,
    addAgent,
    removeAgent,
    loadAgentSkills,
    scanAgent,
  }
}
