import { apiClient } from './client'
import type {
  AgentInfo,
  DiscoveredSkill,
  AddAgentRequest,
  AgentsResponse,
  AgentSkillsResponse,
} from '../types/agent'

export const agentsApi = {
  // List all configured agent directories
  async list(): Promise<AgentInfo[]> {
    const response = await apiClient.get<AgentsResponse>('/v1/agents')
    return response.agents
  },

  // Add a new agent directory
  async add(request: AddAgentRequest): Promise<{ success: boolean; name: string }> {
    return apiClient.post('/v1/agents', request)
  },

  // Remove an agent directory
  async remove(name: string): Promise<{ success: boolean }> {
    return apiClient.delete(`/v1/agents/${encodeURIComponent(name)}`)
  },

  // List skills discovered in an agent directory
  async listSkills(name: string): Promise<DiscoveredSkill[]> {
    const response = await apiClient.get<AgentSkillsResponse>(`/v1/agents/${encodeURIComponent(name)}/skills`)
    return response.skills
  },

  // Trigger a re-scan of an agent directory
  async scan(name: string): Promise<DiscoveredSkill[]> {
    const response = await apiClient.post<AgentSkillsResponse>(`/v1/agents/${encodeURIComponent(name)}/scan`, {})
    return response.skills
  },
}
