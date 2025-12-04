// Skill metadata from API
export interface SkillMetadata {
  name: string
  description: string
  input_schema: Record<string, unknown>
  output_schema: Record<string, unknown> | null
}

// Detailed skill information
export interface SkillDetails {
  name: string
  description: string
  path: string
  runtime_type: 'script' | 'wasm' | 'none'
  input_schema: Record<string, unknown>
  output_schema: Record<string, unknown> | null
  instructions: string
  files: FileInfo[]
}

// File information
export interface FileInfo {
  path: string
  size: number
  file_type: string
}

// File to create with skill
export interface SkillFile {
  path: string
  content: string
}

// Execution configuration
export interface ExecutionConfig {
  type: 'process' | 'wasm'
  command: string[]
  timeout_ms: number
}

// Skill creation payload
export interface CreateSkillPayload {
  name: string
  description: string
  input_schema?: Record<string, unknown>
  output_schema?: Record<string, unknown>
  instructions: string
  files?: SkillFile[]
  execution?: ExecutionConfig
}

// Content update payload
export interface UpdateContentPayload {
  path: string
  content: string
}

// Execution request
export interface ExecuteRequest {
  skill_name: string
  arguments: Record<string, unknown>
  timeout_ms?: number
}

// Execution result
export interface ExecuteResult {
  status: 'ok' | 'error' | 'timeout'
  output: unknown
  stdout?: string
  stderr?: string
  error?: string
  metadata: {
    duration_ms: number
    fuel_consumed?: number
  }
}

// Validation result
export interface ValidationResult {
  valid: boolean
  errors: Array<{ field: string; message: string }>
  warnings: Array<{ field: string; message: string }>
}
