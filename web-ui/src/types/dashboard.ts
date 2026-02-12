// Dashboard Types

export interface SkillStats {
  total: number
  with_scripts: number
  with_wasm: number
}

export interface AgentStats {
  total: number
  total_skills: number
  directories: string[]
}

export interface PackageStats {
  installed: number
}

export interface SecurityStats {
  scans: number
  issues: number
  critical: number
}

export interface DashboardStats {
  skills: SkillStats
  agents: AgentStats
  packages: PackageStats
  security: SecurityStats
}
