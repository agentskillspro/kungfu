<script setup lang="ts">
import { ref, watch, onMounted, onBeforeUnmount, computed } from 'vue'
import loader from '@monaco-editor/loader'

interface Props {
  modelValue: string
  language?: string
  readOnly?: boolean
  height?: string
  theme?: 'vs-dark' | 'vs-light'
}

const props = withDefaults(defineProps<Props>(), {
  language: 'markdown',
  readOnly: false,
  height: '500px',
  theme: 'vs-dark',
})

const emit = defineEmits<{
  (e: 'update:modelValue', value: string): void
  (e: 'save'): void
}>()

const editorRef = ref<HTMLElement | null>(null)
let editor: any = null
let monaco: any = null

const isDark = computed(() => {
  // Check if the document has dark mode class or CSS variable
  if (typeof document !== 'undefined') {
    const bgColor = getComputedStyle(document.documentElement).getPropertyValue('--bg-primary').trim()
    // If background is dark (starts with #1 or #2 typically), use dark theme
    return bgColor.startsWith('#1') || bgColor.startsWith('#2') || bgColor.startsWith('rgb(1') || bgColor.startsWith('rgb(2')
  }
  return true
})

const editorTheme = computed(() => {
  return isDark.value ? 'vs-dark' : 'vs'
})

onMounted(async () => {
  monaco = await loader.init()

  if (!editorRef.value) return

  editor = monaco.editor.create(editorRef.value, {
    value: props.modelValue,
    language: props.language,
    theme: editorTheme.value,
    readOnly: props.readOnly,
    minimap: { enabled: true },
    fontSize: 14,
    fontFamily: 'ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace',
    lineNumbers: 'on',
    wordWrap: 'on',
    scrollBeyondLastLine: false,
    automaticLayout: true,
    tabSize: 2,
    insertSpaces: true,
    renderWhitespace: 'selection',
    folding: true,
    lineDecorationsWidth: 10,
    padding: { top: 12, bottom: 12 },
  })

  // Listen for content changes
  editor.onDidChangeModelContent(() => {
    const value = editor.getValue()
    emit('update:modelValue', value)
  })

  // Keyboard shortcut for save (Ctrl/Cmd + S)
  editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => {
    emit('save')
  })
})

// Watch for external value changes
watch(() => props.modelValue, (newValue) => {
  if (editor && editor.getValue() !== newValue) {
    editor.setValue(newValue)
  }
})

// Watch for language changes
watch(() => props.language, (newLang) => {
  if (editor && monaco) {
    const model = editor.getModel()
    if (model) {
      monaco.editor.setModelLanguage(model, newLang)
    }
  }
})

// Watch for theme changes
watch(editorTheme, (newTheme) => {
  if (monaco) {
    monaco.editor.setTheme(newTheme)
  }
})

onBeforeUnmount(() => {
  if (editor) {
    editor.dispose()
  }
})

// Expose methods
defineExpose({
  focus: () => editor?.focus(),
  format: () => editor?.getAction('editor.action.formatDocument')?.run(),
})
</script>

<template>
  <div
    ref="editorRef"
    class="monaco-editor-container rounded-lg overflow-hidden border"
    :style="{ height, borderColor: 'var(--border-color)' }"
  />
</template>

<style scoped>
.monaco-editor-container {
  width: 100%;
}
</style>
