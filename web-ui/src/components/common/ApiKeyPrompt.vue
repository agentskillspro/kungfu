<script setup lang="ts">
import { ref, watch, nextTick } from 'vue'
import { apiKeyPrompt, submitApiKey } from '../../composables/useApiKey'

const value = ref('')
const input = ref<HTMLInputElement | null>(null)

watch(apiKeyPrompt, async (prompt) => {
  if (prompt) {
    value.value = ''
    await nextTick()
    input.value?.focus()
  }
})

function submit() {
  submitApiKey(value.value.trim() || null)
}
</script>

<template>
  <div
    v-if="apiKeyPrompt"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="api-key-title"
  >
    <form
      class="w-full max-w-md rounded-xl p-6 shadow-xl"
      style="background-color: var(--bg-primary); color: var(--text-primary);"
      @submit.prevent="submit"
    >
      <h2 id="api-key-title" class="text-lg font-semibold">This server needs an API key</h2>
      <p class="mt-2 text-sm" style="color: var(--text-secondary);">
        It was started with <code>--api-key</code> or <code>KUNGFU_API_KEY</code>.
        The key stays in this browser tab only.
      </p>
      <p v-if="apiKeyPrompt.invalid" class="mt-2 text-sm text-red-500">That key was not accepted.</p>
      <input
        ref="input"
        v-model="value"
        type="password"
        autocomplete="off"
        class="input mt-4 w-full"
        placeholder="API key"
        aria-label="API key"
      />
      <div class="mt-4 flex justify-end gap-2">
        <button type="button" class="btn btn-secondary" @click="submitApiKey(null)">Cancel</button>
        <button type="submit" class="btn btn-primary" :disabled="!value.trim()">Continue</button>
      </div>
    </form>
  </div>
</template>
