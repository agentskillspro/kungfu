<script setup lang="ts">
// Code editor built on CodeMirror 6. Bundled with the UI (no CDN), so the
// editor works on air-gapped installs.
import { ref, watch, onMounted, onBeforeUnmount } from 'vue'
import { EditorState, Compartment, type Extension } from '@codemirror/state'
import { EditorView, keymap } from '@codemirror/view'
import { basicSetup } from 'codemirror'
import { indentWithTab } from '@codemirror/commands'
import { StreamLanguage } from '@codemirror/language'
import { markdown } from '@codemirror/lang-markdown'
import { python } from '@codemirror/lang-python'
import { javascript } from '@codemirror/lang-javascript'
import { json } from '@codemirror/lang-json'
import { shell } from '@codemirror/legacy-modes/mode/shell'
import { yaml } from '@codemirror/legacy-modes/mode/yaml'
import { toml } from '@codemirror/legacy-modes/mode/toml'
import { oneDark } from '@codemirror/theme-one-dark'
import { useTheme } from '../../composables/useTheme'

interface Props {
  modelValue: string
  language?: string
  readOnly?: boolean
  height?: string
}

const props = withDefaults(defineProps<Props>(), {
  language: 'markdown',
  readOnly: false,
  height: '500px',
})

const emit = defineEmits<{
  (e: 'update:modelValue', value: string): void
  (e: 'save'): void
}>()

const host = ref<HTMLElement | null>(null)
let view: EditorView | null = null
const languageSlot = new Compartment()
const themeSlot = new Compartment()
const readOnlySlot = new Compartment()

function languageFor(name: string): Extension {
  switch (name) {
    case 'markdown': return markdown()
    case 'python': return python()
    case 'javascript': return javascript()
    case 'typescript': return javascript({ typescript: true })
    case 'json': return json()
    case 'shell': return StreamLanguage.define(shell)
    case 'yaml': return StreamLanguage.define(yaml)
    case 'toml': return StreamLanguage.define(toml)
    default: return []
  }
}

const { isDark } = useTheme()

function themeFor(dark: boolean): Extension {
  return dark ? oneDark : []
}

onMounted(() => {
  if (!host.value) return
  view = new EditorView({
    parent: host.value,
    state: EditorState.create({
      doc: props.modelValue,
      extensions: [
        basicSetup,
        keymap.of([
          indentWithTab,
          { key: 'Mod-s', preventDefault: true, run: () => { emit('save'); return true } },
        ]),
        EditorView.lineWrapping,
        languageSlot.of(languageFor(props.language)),
        themeSlot.of(themeFor(isDark.value)),
        readOnlySlot.of(EditorState.readOnly.of(props.readOnly)),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) emit('update:modelValue', update.state.doc.toString())
        }),
        EditorView.theme({ '&': { height: '100%' }, '.cm-scroller': { fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace', fontSize: '14px' } }),
      ],
    }),
  })
})

watch(() => props.modelValue, (value) => {
  if (view && view.state.doc.toString() !== value) {
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } })
  }
})
watch(() => props.language, (lang) => {
  view?.dispatch({ effects: languageSlot.reconfigure(languageFor(lang)) })
})
watch(() => props.readOnly, (ro) => {
  view?.dispatch({ effects: readOnlySlot.reconfigure(EditorState.readOnly.of(ro)) })
})
watch(isDark, (dark) => {
  view?.dispatch({ effects: themeSlot.reconfigure(themeFor(dark)) })
})

onBeforeUnmount(() => view?.destroy())

defineExpose({ focus: () => view?.focus() })
</script>

<template>
  <div
    ref="host"
    class="code-editor rounded-lg overflow-hidden border"
    :style="{ height, borderColor: 'var(--border-color)' }"
  />
</template>

<style scoped>
.code-editor {
  width: 100%;
}
</style>
