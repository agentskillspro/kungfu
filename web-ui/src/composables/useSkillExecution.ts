import { ref, type Ref } from 'vue'
import { skillsApi } from '../api/skills'
import type { ExecuteResult } from '../types/skill'

export function useSkillExecution(skillName: Ref<string>) {
  const executing = ref(false)
  const result = ref<ExecuteResult | null>(null)
  const error = ref<string | null>(null)
  const history = ref<ExecuteResult[]>([])

  async function execute(args: Record<string, unknown>, timeoutMs?: number): Promise<boolean> {
    executing.value = true
    error.value = null
    result.value = null

    try {
      const execResult = await skillsApi.execute({
        skill_name: skillName.value,
        arguments: args,
        timeout_ms: timeoutMs,
      })

      result.value = execResult
      history.value = [execResult, ...history.value.slice(0, 9)] // Keep last 10

      return execResult.status === 'ok'
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Execution failed'
      return false
    } finally {
      executing.value = false
    }
  }

  function clearResult() {
    result.value = null
    error.value = null
  }

  function clearHistory() {
    history.value = []
  }

  return {
    executing,
    result,
    error,
    history,
    execute,
    clearResult,
    clearHistory,
  }
}
