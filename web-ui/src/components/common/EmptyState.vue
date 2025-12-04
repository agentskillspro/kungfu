<script setup lang="ts">
defineProps<{
  title: string
  description?: string
}>()
</script>

<template>
  <div class="text-center py-12">
    <svg
      class="mx-auto h-12 w-12"
      style="color: var(--text-muted);"
      fill="none"
      stroke="currentColor"
      viewBox="0 0 24 24"
    >
      <path
        stroke-linecap="round"
        stroke-linejoin="round"
        stroke-width="2"
        d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
      />
    </svg>
    <h3 class="mt-2 text-sm font-medium" style="color: var(--text-primary);">{{ title }}</h3>
    <p v-if="description" class="mt-1 text-sm" style="color: var(--text-muted);">{{ description }}</p>
    <div class="mt-6">
      <slot />
    </div>
  </div>
</template>
