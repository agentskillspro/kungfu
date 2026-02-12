// Agent Directory Types - for skill discovery across AI tools (Claude Code, Cursor, etc.)

export type AgentType = 'universal' | 'claude' | 'kungfu' | 'custom'
export type AgentScope = 'project' | 'global'

// Agent directory configuration
export interface AgentInfo {
  name: string
  agent_type: AgentType
  skills_dir: string
  expanded_path: string | null
  scope: AgentScope
  enabled: boolean
  skill_count: number
  last_scan: string | null
  exists: boolean
}

// Discovered skill in an agent directory
export interface DiscoveredSkill {
  name: string
  description: string
  path: string
  has_scripts: boolean
  has_wasm: boolean
  version: string | null
  author: string | null
}

// Request to add a new agent directory
export interface AddAgentRequest {
  name: string
  skills_dir: string
  agent_type?: string
}

// Response for listing agents
export interface AgentsResponse {
  agents: AgentInfo[]
}

// Response for listing skills in an agent
export interface AgentSkillsResponse {
  skills: DiscoveredSkill[]
}
