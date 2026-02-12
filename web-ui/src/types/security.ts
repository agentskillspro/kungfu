// Security Scanner Types

export type SecurityStatus = 'CLEAN' | 'WARNING' | 'CRITICAL' | 'ERROR'
export type IssueSeverity = 'Info' | 'Warning' | 'Critical'
export type IssueCategory =
  | 'Url'
  | 'DangerousPattern'
  | 'HiddenCharacter'
  | 'Obfuscation'
  | 'FileAccess'
  | 'NetworkAccess'
  | 'Dependency'
  | 'PromptInjection'
  | 'Other'

export type UrlReputation = 'Safe' | 'Unknown' | 'Malicious' | 'NewDomain'

export interface SecurityIssue {
  severity: IssueSeverity
  category: IssueCategory
  message: string
  file?: string
  line?: number
  recommendation?: string
}

export interface UrlInfo {
  url: string
  file: string
  line: number
  context: string
  reputation: UrlReputation
}

export interface PatternMatch {
  pattern_name: string
  pattern_description: string
  severity: IssueSeverity
  file: string
  line: number
  matched_text: string
  context: string
}

export interface ScanResult {
  id?: number
  skill_name: string
  skill_path: string
  overall_status: SecurityStatus
  issues: SecurityIssue[]
  urls_found: UrlInfo[]
  patterns_found: PatternMatch[]
  summary: string
  scan_time: string
}

export interface SecuritySummary {
  total_skills: number
  total_scanned: number
  clean: number
  warning: number
  critical: number
  error: number
  not_scanned: number
}

export interface ScanAllResponse {
  total: number
  results: ScanResult[]
  errors: ScanError[]
}

export interface ScanError {
  skill_name: string
  error: string
}

export interface SkillHistoryResponse {
  skill_name: string
  results: ScanResult[]
}
