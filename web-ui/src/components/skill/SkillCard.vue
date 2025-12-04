<script setup lang="ts">
import type { SkillMetadata } from '../../types/skill'

defineProps<{
  skill: SkillMetadata
}>()

const emit = defineEmits<{
  view: [name: string]
  edit: [name: string]
  delete: [name: string]
}>()
</script>

<template>
  <div class="card hover:shadow-lg transition-all cursor-pointer group" @click="emit('view', skill.name)">
    <div class="card-body">
      <div class="flex justify-between items-start">
        <div class="flex-1 min-w-0">
          <h3 class="text-lg font-semibold truncate" style="color: var(--text-primary);">{{ skill.name }}</h3>
          <p class="mt-1 text-sm line-clamp-2" style="color: var(--text-muted);">{{ skill.description }}</p>
        </div>
        <div class="ml-4 flex-shrink-0 flex space-x-2 opacity-0 group-hover:opacity-100 transition-opacity">
          <button
            class="p-1.5 rounded-md transition-colors"
            style="color: var(--text-muted);"
            @click.stop="emit('edit', skill.name)"
            @mouseenter="($event.target as HTMLElement).style.color = '#3b82f6'"
            @mouseleave="($event.target as HTMLElement).style.color = 'var(--text-muted)'"
            title="Edit"
          >
            <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z" />
            </svg>
          </button>
          <button
            class="p-1.5 rounded-md transition-colors"
            style="color: var(--text-muted);"
            @click.stop="emit('delete', skill.name)"
            @mouseenter="($event.target as HTMLElement).style.color = '#ef4444'"
            @mouseleave="($event.target as HTMLElement).style.color = 'var(--text-muted)'"
            title="Delete"
          >
            <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
            </svg>
          </button>
        </div>
      </div>

      <!-- Schema indicator -->
      <div class="mt-3 flex items-center space-x-2">
        <span
          v-if="skill.input_schema && Object.keys(skill.input_schema).length > 0"
          class="badge badge-blue"
        >
          Input Schema
        </span>
        <span
          v-if="skill.output_schema"
          class="badge badge-green"
        >
          Output Schema
        </span>
      </div>
    </div>
  </div>
</template>
