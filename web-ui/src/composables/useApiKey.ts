// The API key for servers started with --api-key / KUNGFU_API_KEY.
// Kept in sessionStorage: it survives reloads but not closing the tab.

import { ref } from 'vue'

const STORAGE_KEY = 'kungfu-api-key'

export const apiKey = ref<string>(sessionStorage.getItem(STORAGE_KEY) ?? '')
export const apiKeyPrompt = ref<{ invalid: boolean } | null>(null)

let pending: Promise<boolean> | null = null
let settle: ((ok: boolean) => void) | null = null

/** Ask the user for a key. Resolves true if one was entered. */
export function requestApiKey(invalid: boolean): Promise<boolean> {
  if (!pending) {
    apiKeyPrompt.value = { invalid }
    pending = new Promise((resolve) => { settle = resolve })
  }
  return pending
}

export function submitApiKey(key: string | null) {
  if (key) {
    apiKey.value = key
    sessionStorage.setItem(STORAGE_KEY, key)
  }
  apiKeyPrompt.value = null
  settle?.(Boolean(key))
  pending = null
  settle = null
}

export function forgetApiKey() {
  apiKey.value = ''
  sessionStorage.removeItem(STORAGE_KEY)
}
