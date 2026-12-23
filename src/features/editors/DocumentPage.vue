<script setup lang="ts">
import { defineAsyncComponent } from 'vue'
import { useI18n } from 'vue-i18n'
import { Pencil } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { extension, titleOf } from '@/api'
import { session } from '@/features/profiles/session'
import { documentIcons } from '@/features/workspace/documentIcons'
import { useFileActions } from '@/features/workspace/useFileActions'
import { report } from '@/ui/feedback'
import DocumentConflict from './DocumentConflict.vue'
import { activeDocument } from './useDocument'

const MarkdownEditor = defineAsyncComponent(() => import('./MarkdownEditor.vue'))
const DiagramEditor = defineAsyncComponent(() => import('./DiagramEditor.vue'))
const BoardEditor = defineAsyncComponent(() => import('./board/BoardEditor.vue'))
const SequenceEditor = defineAsyncComponent(() => import('./sequence/SequenceEditor.vue'))
const editors = {
  '.table.json': defineAsyncComponent(() => import('./studio/TableEditor.vue')),
  '.mind.json': defineAsyncComponent(() => import('./studio/MindEditor.vue')),
  '.canvas.json': defineAsyncComponent(() => import('./studio/CanvasEditor.vue')),
  '.gantt.json': defineAsyncComponent(() => import('./studio/GanttEditor.vue')),
  '.erd.json': defineAsyncComponent(() => import('./studio/ErdEditor.vue')),
  '.slides.json': defineAsyncComponent(() => import('./studio/SlidesEditor.vue')),
  '.md': MarkdownEditor,
  '.inote.json': DiagramEditor,
  '.todo.json': BoardEditor,
  '.mmd': SequenceEditor,
}
const { t } = useI18n()
const { changeDocument } = useFileActions()
const {
  location: doc,
  initial,
  editor,
  status,
  change,
  generation,
  conflict,
} = activeDocument
</script>

<template>
  <section v-if="doc" class="document-page">
    <div class="doc-heading">
      <component :is="documentIcons[extension(doc.name)]" />
      <h1>{{ titleOf(doc.name) }}</h1>
      <span class="save-state">{{ t(status) }}</span>
      <Button
        size="icon-sm"
        variant="ghost"
        :aria-label="t('rename')"
        @click="changeDocument(doc.folder, doc.name, true)"
      >
        <Pencil />
      </Button>
    </div>
    <DocumentConflict v-if="conflict" />
    <component
      :is="editors[extension(doc.name)]"
      :key="generation"
      ref="editor"
      :initial="initial"
      :theme="session.settings.theme"
      @change="change"
      @error="report"
    />
  </section>
</template>
