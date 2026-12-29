<script setup lang="ts">
import {
  defineAsyncComponent,
  onActivated,
  onMounted,
  onBeforeUnmount,
  ref,
  nextTick,
} from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { EditorState } from '@codemirror/state'
import { CrepeBuilder } from '@milkdown/crepe/builder'
import { codeMirror } from '@milkdown/crepe/feature/code-mirror'
import { placeholder } from '@milkdown/crepe/feature/placeholder'
import { listItem } from '@milkdown/crepe/feature/list-item'
import { table } from '@milkdown/crepe/feature/table'
import { toolbar } from '@milkdown/crepe/feature/toolbar'
import { linkTooltip } from '@milkdown/crepe/feature/link-tooltip'
import '@milkdown/crepe/theme/common/toolbar.css'
import '@milkdown/crepe/theme/common/link-tooltip.css'
import '@milkdown/crepe/theme/common/prosemirror.css'
import '@milkdown/crepe/theme/common/reset.css'
import '@milkdown/crepe/theme/common/list-item.css'
import '@milkdown/crepe/theme/common/table.css'
import '@milkdown/crepe/theme/common/placeholder.css'
import '@milkdown/crepe/theme/common/code-mirror.css'
import '@milkdown/crepe/theme/classic.css'
import './markdown.css'
import { BookOpen, Code2, Text } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { openLink } from '@/api'
import { codeMirrorRu } from '@/i18n'
import { markdownHelpRoute } from '@/navigation'
import { markdownLinks } from './markdownLinks'
import { markdownBlocks } from './markdownBlocks'
import { codeLanguages, languageLabel, markdownHighlighting } from './markdownCode'

const MarkdownSource = defineAsyncComponent(() => import('./MarkdownSource.vue'))
const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [text: string]; error: [message: string] }>()
const { t, locale } = useI18n()
const visual = ref(true)
const shell = ref<HTMLElement>()
const host = ref<HTMLElement>()
const source = ref(props.initial)
let editor: CrepeBuilder | undefined
let ready = false
let disposed = false
let generation = 0

// KeepAlive moves the page out of the DOM. WebView2 resets scroll offsets on reattach.
const positions = new Map<HTMLElement, number>()

onBeforeRouteLeave((to) => {
  positions.clear()

  if (to.name !== 'markdownHelp' || !shell.value?.getClientRects().length) {
    return
  }

  let pane = shell.value.querySelector<HTMLElement>('.prose-host, .cm-scroller')

  while (pane && !pane.classList.contains('route-page')) {
    if (pane.scrollTop) {
      positions.set(pane, pane.scrollTop)
    }

    pane = pane.parentElement
  }
})

onActivated(() => {
  for (const [pane, top] of positions) {
    pane.scrollTop = top
  }

  positions.clear()
})

function read() {
  return visual.value && ready && editor ? editor.getMarkdown() : source.value
}

defineExpose({ read })

function changeSource(text: string) {
  source.value = text
  emit('change', text)
}

async function mountEditor() {
  const gen = ++generation

  await nextTick()

  if (!host.value || disposed || gen !== generation) {
    return
  }

  const instance = new CrepeBuilder({
    root: host.value,
    defaultValue: source.value,
    preserveSource: true,
  })
    .addFeature(placeholder, { text: t('write'), mode: 'doc' })
    .addFeature(listItem)
    .addFeature(table)
    .addFeature(codeMirror, {
      languages: codeLanguages,
      theme: markdownHighlighting,
      extensions: locale.value === 'ru' ? [EditorState.phrases.of(codeMirrorRu)] : [],
      copyText: t('copy'),
      searchPlaceholder: t('searchCodeLanguage'),
      noResultText: t('noCodeLanguage'),
      renderLanguage: (name) => (name === 'text' ? t('plainText') : languageLabel(name)),
    })
    .addFeature(linkTooltip, { inputPlaceholder: t('pasteLink') })
    .addFeature(toolbar, {
      boldLabel: t('bold'),
      italicLabel: t('italic'),
      strikethroughLabel: t('strike'),
      codeLabel: t('inlineCode'),
      linkLabel: t('link'),
    })

  instance.editor.use(markdownBlocks).use(
    markdownLinks((href) => {
      openLink(href).catch(() => emit('error', t('errors.openLink')))
    }),
  )

  instance.on((listener) =>
    listener.updated(() => {
      if (ready && editor === instance && !disposed) {
        emit('change', instance.getMarkdown())
      }
    }),
  )
  editor = instance

  try {
    await instance.create()

    if (disposed || gen !== generation) {
      await instance.destroy()

      return
    }

    ready = true
  } catch (e) {
    if (!disposed && gen === generation) {
      visual.value = false
      emit('error', String(e))
    }
  }
}

async function setMode(next: boolean) {
  if (next === visual.value) {
    return
  }

  if (!next) {
    source.value = read()
    emit('change', source.value)
    const previous = ready ? editor : undefined

    generation++
    editor = undefined
    ready = false
    visual.value = false

    await previous?.destroy()

    return
  }

  visual.value = true
  await mountEditor()
}

onMounted(mountEditor)
onBeforeUnmount(() => {
  disposed = true

  if (ready) {
    return editor?.destroy()
  }
})
</script>

<template>
  <div ref="shell" class="md-shell">
    <div class="editor-tools flex-wrap">
      <Button size="sm" :variant="visual ? 'secondary' : 'ghost'" @click="setMode(true)">
        <Text />
        {{ t('visual') }}
      </Button>
      <Button
        size="sm"
        :variant="!visual ? 'secondary' : 'ghost'"
        @click="setMode(false)"
      >
        <Code2 />
        {{ t('source') }}
      </Button>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        class="ml-auto"
        @click="$router.push(markdownHelpRoute())"
      >
        <BookOpen />
        {{ t('markdownHelp.title') }}
      </Button>
    </div>
    <div v-if="visual" ref="host" class="prose-host"></div>
    <MarkdownSource v-else :initial="source" @change="changeSource" />
  </div>
</template>
