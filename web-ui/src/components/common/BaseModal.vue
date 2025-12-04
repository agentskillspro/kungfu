<script setup lang="ts">
import { watch } from 'vue'

const props = defineProps<{
  open: boolean
  title?: string
}>()

const emit = defineEmits<{
  close: []
}>()

function handleClose() {
  emit('close')
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    handleClose()
  }
}

watch(() => props.open, (open) => {
  if (open) {
    document.addEventListener('keydown', handleKeydown)
    document.body.style.overflow = 'hidden'
  } else {
    document.removeEventListener('keydown', handleKeydown)
    document.body.style.overflow = ''
  }
})
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition-opacity duration-200"
      enter-from-class="opacity-0"
      enter-to-class="opacity-100"
      leave-active-class="transition-opacity duration-200"
      leave-from-class="opacity-100"
      leave-to-class="opacity-0"
    >
      <div
        v-if="open"
        class="fixed inset-0 z-50 overflow-y-auto"
      >
        <!-- Backdrop -->
        <div
          class="fixed inset-0 bg-black/60 backdrop-blur-sm"
          @click="handleClose"
        />

        <!-- Modal -->
        <div class="flex min-h-full items-center justify-center p-4">
          <div
            class="relative rounded-xl shadow-2xl max-w-lg w-full transition-theme"
            style="background-color: var(--bg-primary); border: 1px solid var(--border-color);"
            @click.stop
          >
            <!-- Header -->
            <div v-if="title" class="px-6 py-4" style="border-bottom: 1px solid var(--border-color);">
              <h3 class="text-lg font-semibold" style="color: var(--text-primary);">{{ title }}</h3>
              <button
                class="absolute top-4 right-4 p-1 rounded-md transition-colors"
                style="color: var(--text-muted);"
                @click="handleClose"
                @mouseenter="($event.target as HTMLElement).style.backgroundColor = 'var(--bg-tertiary)'"
                @mouseleave="($event.target as HTMLElement).style.backgroundColor = 'transparent'"
              >
                <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
                </svg>
              </button>
            </div>

            <!-- Content -->
            <div class="px-6 py-4">
              <slot />
            </div>

            <!-- Footer -->
            <div v-if="$slots.footer" class="px-6 py-4 rounded-b-xl" style="border-top: 1px solid var(--border-color); background-color: var(--bg-secondary);">
              <slot name="footer" />
            </div>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>
