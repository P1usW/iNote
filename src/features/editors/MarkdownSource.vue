<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { EditorView } from '@codemirror/view'
import { minimalSetup } from 'codemirror'
import { markdownHighlighting, markdownOptions } from './markdownCode'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [text: string] }>()
const { t } = useI18n()
const host = ref<HTMLElement>()
let view: EditorView | undefined

onMounted(() => {
  const separator = props.initial.match(/\r\n?|\n/)?.[0] ?? '\n'

  view = new EditorView({
    parent: host.value,
    doc: props.initial,
    extensions: [
      minimalSetup,
      markdown({ base: markdownLanguage, ...markdownOptions }),
      markdownHighlighting,
      EditorView.lineWrapping,
      EditorView.contentAttributes.of({ 'aria-label': t('source'), spellcheck: 'false' }),
      EditorView.updateListener.of(({ docChanged, state }) => {
        if (docChanged) {
          emit('change', state.doc.sliceString(0, undefined, separator))
        }
      }),
    ],
  })
})

onBeforeUnmount(() => view?.destroy())
</script>

<template>
  <div ref="host" class="markdown-source"></div>
</template>
