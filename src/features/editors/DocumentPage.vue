<script setup lang="ts">
import { defineAsyncComponent } from 'vue'
import { useI18n } from 'vue-i18n'
import { FileText, Network, Pencil } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { extension, titleOf } from '@/api'
import { session } from '@/features/profiles/session'
import { useFileActions } from '@/features/workspace/useFileActions'
import { report } from '@/ui/feedback'
import { activeDocument } from './useDocument'

const MarkdownEditor = defineAsyncComponent(() => import('./MarkdownEditor.vue'))
const DiagramEditor = defineAsyncComponent(() => import('./DiagramEditor.vue'))
const { t } = useI18n()
const { changeDocument } = useFileActions()
const { location: doc, initial, editor, status, change } = activeDocument
</script>

<template>
  <section v-if="doc" class="document-page">
    <div class="doc-heading">
      <component :is="extension(doc.name) === '.md' ? FileText : Network" />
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
    <component
      :is="extension(doc.name) === '.md' ? MarkdownEditor : DiagramEditor"
      :key="$route.path"
      ref="editor"
      :initial="initial"
      :theme="session.settings.theme"
      @change="change"
      @error="report"
    />
  </section>
</template>
