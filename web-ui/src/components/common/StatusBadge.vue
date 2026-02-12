<script setup lang="ts">
import { computed } from 'vue'

type Status = 'clean' | 'warning' | 'critical' | 'error' | 'info' | 'success' | 'pending'

const props = withDefaults(
  defineProps<{
    status: Status
    size?: 'sm' | 'md' | 'lg'
    showIcon?: boolean
  }>(),
  {
    size: 'md',
    showIcon: true,
  }
)

const statusConfig = computed(() => {
  const configs: Record<Status, { label: string; color: string; bgColor: string; icon: string }> = {
    clean: {
      label: 'Clean',
      color: '#22c55e',
      bgColor: 'rgba(34, 197, 94, 0.1)',
      icon: 'M9 12.75L11.25 15 15 9.75M21 12a9 9 0 11-18 0 9 9 0 0118 0z',
    },
    success: {
      label: 'Success',
      color: '#22c55e',
      bgColor: 'rgba(34, 197, 94, 0.1)',
      icon: 'M9 12.75L11.25 15 15 9.75M21 12a9 9 0 11-18 0 9 9 0 0118 0z',
    },
    warning: {
      label: 'Warning',
      color: '#eab308',
      bgColor: 'rgba(234, 179, 8, 0.1)',
      icon: 'M12 9v3.75m9-.75a9 9 0 11-18 0 9 9 0 0118 0zm-9 3.75h.008v.008H12v-.008z',
    },
    critical: {
      label: 'Critical',
      color: '#ef4444',
      bgColor: 'rgba(239, 68, 68, 0.1)',
      icon: 'M12 9v3.75m-9.303 3.376c-.866 1.5.217 3.374 1.948 3.374h14.71c1.73 0 2.813-1.874 1.948-3.374L13.949 3.378c-.866-1.5-3.032-1.5-3.898 0L2.697 16.126zM12 15.75h.007v.008H12v-.008z',
    },
    error: {
      label: 'Error',
      color: '#ef4444',
      bgColor: 'rgba(239, 68, 68, 0.1)',
      icon: 'M9.75 9.75l4.5 4.5m0-4.5l-4.5 4.5M21 12a9 9 0 11-18 0 9 9 0 0118 0z',
    },
    info: {
      label: 'Info',
      color: '#3b82f6',
      bgColor: 'rgba(59, 130, 246, 0.1)',
      icon: 'M11.25 11.25l.041-.02a.75.75 0 011.063.852l-.708 2.836a.75.75 0 001.063.853l.041-.021M21 12a9 9 0 11-18 0 9 9 0 0118 0zm-9-3.75h.008v.008H12V8.25z',
    },
    pending: {
      label: 'Pending',
      color: '#6b7280',
      bgColor: 'rgba(107, 114, 128, 0.1)',
      icon: 'M12 6v6h4.5m4.5 0a9 9 0 11-18 0 9 9 0 0118 0z',
    },
  }
  return configs[props.status]
})

const sizeClasses = computed(() => {
  const sizes = {
    sm: 'px-2 py-0.5 text-xs',
    md: 'px-2.5 py-1 text-sm',
    lg: 'px-3 py-1.5 text-base',
  }
  return sizes[props.size]
})

const iconSize = computed(() => {
  const sizes = { sm: 'w-3 h-3', md: 'w-4 h-4', lg: 'w-5 h-5' }
  return sizes[props.size]
})
</script>

<template>
  <span
    class="inline-flex items-center gap-1 rounded-full font-medium"
    :class="sizeClasses"
    :style="{
      backgroundColor: statusConfig.bgColor,
      color: statusConfig.color,
    }"
  >
    <svg
      v-if="showIcon"
      :class="iconSize"
      fill="none"
      viewBox="0 0 24 24"
      stroke-width="1.5"
      stroke="currentColor"
    >
      <path stroke-linecap="round" stroke-linejoin="round" :d="statusConfig.icon" />
    </svg>
    {{ statusConfig.label }}
  </span>
</template>
