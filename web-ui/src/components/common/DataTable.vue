<script setup lang="ts" generic="T extends Record<string, any>">
import { computed, ref } from 'vue'

interface Column<T> {
  key: keyof T | string
  label: string
  sortable?: boolean
  width?: string
  align?: 'left' | 'center' | 'right'
}

const props = withDefaults(
  defineProps<{
    columns: Column<T>[]
    data: T[]
    loading?: boolean
    emptyMessage?: string
    rowKey?: keyof T
    striped?: boolean
    hoverable?: boolean
  }>(),
  {
    loading: false,
    emptyMessage: 'No data available',
    striped: true,
    hoverable: true,
  }
)

const emit = defineEmits<{
  (e: 'row-click', row: T): void
}>()

const sortKey = ref<string | null>(null)
const sortDirection = ref<'asc' | 'desc'>('asc')

const sortedData = computed(() => {
  if (!sortKey.value) return props.data

  return [...props.data].sort((a, b) => {
    const aVal = a[sortKey.value as keyof T]
    const bVal = b[sortKey.value as keyof T]

    if (aVal == null) return 1
    if (bVal == null) return -1

    let comparison = 0
    if (typeof aVal === 'string' && typeof bVal === 'string') {
      comparison = aVal.localeCompare(bVal)
    } else if (typeof aVal === 'number' && typeof bVal === 'number') {
      comparison = aVal - bVal
    } else {
      comparison = String(aVal).localeCompare(String(bVal))
    }

    return sortDirection.value === 'asc' ? comparison : -comparison
  })
})

function toggleSort(column: Column<T>) {
  if (!column.sortable) return

  const key = String(column.key)
  if (sortKey.value === key) {
    sortDirection.value = sortDirection.value === 'asc' ? 'desc' : 'asc'
  } else {
    sortKey.value = key
    sortDirection.value = 'asc'
  }
}

function getCellValue(row: T, key: string): any {
  // Support nested keys like 'user.name'
  return key.split('.').reduce((obj, k) => obj?.[k], row as any)
}
</script>

<template>
  <div class="overflow-x-auto">
    <table class="w-full">
      <thead>
        <tr style="border-bottom: 1px solid var(--border-color);">
          <th
            v-for="column in columns"
            :key="String(column.key)"
            class="px-4 py-3 text-left text-sm font-medium"
            :class="{
              'cursor-pointer hover:opacity-80': column.sortable,
              'text-left': column.align === 'left' || !column.align,
              'text-center': column.align === 'center',
              'text-right': column.align === 'right',
            }"
            :style="{ width: column.width, color: 'var(--text-muted)' }"
            @click="toggleSort(column)"
          >
            <span class="inline-flex items-center gap-1">
              {{ column.label }}
              <svg
                v-if="column.sortable && sortKey === String(column.key)"
                class="w-4 h-4"
                fill="none"
                viewBox="0 0 24 24"
                stroke-width="1.5"
                stroke="currentColor"
              >
                <path
                  v-if="sortDirection === 'asc'"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  d="M4.5 15.75l7.5-7.5 7.5 7.5"
                />
                <path
                  v-else
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  d="M19.5 8.25l-7.5 7.5-7.5-7.5"
                />
              </svg>
            </span>
          </th>
        </tr>
      </thead>

      <tbody>
        <!-- Loading State -->
        <tr v-if="loading">
          <td :colspan="columns.length" class="px-4 py-8 text-center">
            <div class="flex items-center justify-center gap-2">
              <svg
                class="w-5 h-5 animate-spin"
                style="color: var(--text-muted);"
                fill="none"
                viewBox="0 0 24 24"
              >
                <circle
                  class="opacity-25"
                  cx="12"
                  cy="12"
                  r="10"
                  stroke="currentColor"
                  stroke-width="4"
                />
                <path
                  class="opacity-75"
                  fill="currentColor"
                  d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"
                />
              </svg>
              <span style="color: var(--text-muted);">Loading...</span>
            </div>
          </td>
        </tr>

        <!-- Empty State -->
        <tr v-else-if="sortedData.length === 0">
          <td
            :colspan="columns.length"
            class="px-4 py-8 text-center"
            style="color: var(--text-muted);"
          >
            {{ emptyMessage }}
          </td>
        </tr>

        <!-- Data Rows -->
        <tr
          v-else
          v-for="(row, index) in sortedData"
          :key="rowKey ? String(row[rowKey]) : index"
          class="transition-colors"
          :class="{
            'cursor-pointer': $attrs.onRowClick,
          }"
          :style="{
            borderBottom: '1px solid var(--border-color)',
            backgroundColor: striped && index % 2 === 1 ? 'var(--bg-secondary)' : 'transparent',
          }"
          @click="emit('row-click', row)"
          @mouseover="(e) => hoverable && ((e.currentTarget as HTMLElement).style.backgroundColor = 'var(--bg-tertiary)')"
          @mouseleave="(e) => hoverable && ((e.currentTarget as HTMLElement).style.backgroundColor = striped && index % 2 === 1 ? 'var(--bg-secondary)' : 'transparent')"
        >
          <td
            v-for="column in columns"
            :key="String(column.key)"
            class="px-4 py-3 text-sm"
            :class="{
              'text-left': column.align === 'left' || !column.align,
              'text-center': column.align === 'center',
              'text-right': column.align === 'right',
            }"
            style="color: var(--text-primary);"
          >
            <slot :name="`cell-${String(column.key)}`" :row="row" :value="getCellValue(row, String(column.key))">
              {{ getCellValue(row, String(column.key)) }}
            </slot>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
