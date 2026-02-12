<script setup lang="ts">
import { computed } from 'vue'

interface Tab {
  id: string
  label: string
  icon?: string
  disabled?: boolean
}

const props = defineProps<{
  tabs: Tab[]
  modelValue?: string
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: string): void
}>()

const activeTab = computed({
  get: () => props.modelValue || props.tabs[0]?.id || '',
  set: (value) => emit('update:modelValue', value),
})

function selectTab(tab: Tab) {
  if (!tab.disabled) {
    activeTab.value = tab.id
  }
}
</script>

<template>
  <div class="tab-panel">
    <!-- Tab Headers -->
    <div
      class="flex border-b"
      style="border-color: var(--border-color);"
    >
      <button
        v-for="tab in tabs"
        :key="tab.id"
        class="px-4 py-3 text-sm font-medium transition-colors relative"
        :class="{
          'cursor-not-allowed opacity-50': tab.disabled,
        }"
        :style="{
          color: activeTab === tab.id ? 'var(--accent-primary)' : 'var(--text-muted)',
        }"
        @click="selectTab(tab)"
      >
        <span class="flex items-center gap-2">
          <svg
            v-if="tab.icon"
            class="w-4 h-4"
            fill="none"
            viewBox="0 0 24 24"
            stroke-width="1.5"
            stroke="currentColor"
          >
            <path stroke-linecap="round" stroke-linejoin="round" :d="tab.icon" />
          </svg>
          {{ tab.label }}
        </span>
        <!-- Active indicator -->
        <div
          v-if="activeTab === tab.id"
          class="absolute bottom-0 left-0 right-0 h-0.5"
          style="background-color: var(--accent-primary);"
        />
      </button>
    </div>

    <!-- Tab Content -->
    <div class="tab-content mt-4">
      <slot :active-tab="activeTab" />
    </div>
  </div>
</template>
