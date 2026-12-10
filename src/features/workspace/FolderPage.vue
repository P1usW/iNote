<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  Columns3,
  FileText,
  FolderOpen,
  Network,
  Pencil,
  Plus,
  Trash2,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { documentKinds, extension, titleOf } from '@/api'
import { documentRoute } from '@/navigation'
import { folders } from './folders'
import { useFileActions } from './useFileActions'

const props = defineProps<{ folderName: string }>()
const folder = computed(() => folders.value.find((f) => f.name === props.folderName))
const router = useRouter()
const { t } = useI18n()
const { changeFolder, createDocument, changeDocument } = useFileActions()
const icons = { '.md': FileText, '.inote.json': Network, '.todo.json': Columns3 }
</script>

<template>
  <section v-if="folder" class="page folder-page">
    <div class="page-mark"><FolderOpen /></div>
    <div class="page-title">
      <h1>{{ folder.name }}</h1>
      <Button
        variant="ghost"
        size="icon-sm"
        :aria-label="t('rename')"
        @click="changeFolder(folder.name, true)"
      >
        <Pencil />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        :aria-label="t('remove')"
        @click="changeFolder(folder.name, false)"
      >
        <Trash2 />
      </Button>
    </div>
    <div class="actions">
      <Button @click="createDocument(folder.name, '.md')">
        <Plus />
        {{ t('newNote') }}
      </Button>
      <Button variant="outline" @click="createDocument(folder.name, '.inote.json')">
        <Network />
        {{ t('newDiagram') }}
      </Button>
      <Button variant="outline" @click="createDocument(folder.name, '.todo.json')">
        <Columns3 />
        {{ t('newBoard') }}
      </Button>
    </div>
    <div class="list-caption">
      {{ t('docs') }}
      <span>{{ folder.documents.length }}</span>
    </div>
    <div v-if="!folder.documents.length" class="empty-list">
      <FileText />
      <h2>{{ t('emptyFolder') }}</h2>
      <p>{{ t('emptyHint') }}</p>
    </div>
    <div v-for="name in folder.documents" :key="name" class="doc-row">
      <button @click="router.push(documentRoute(folder.name, name))">
        <component :is="icons[extension(name)]" />
        <span>{{ titleOf(name) }}</span>
        <small>{{ t(documentKinds[extension(name)].label) }}</small>
      </button>
      <Button
        variant="ghost"
        size="icon-sm"
        :aria-label="t('rename') + ' ' + titleOf(name)"
        @click="changeDocument(folder.name, name, true)"
      >
        <Pencil />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        :aria-label="t('remove') + ' ' + titleOf(name)"
        @click="changeDocument(folder.name, name, false)"
      >
        <Trash2 />
      </Button>
    </div>
  </section>
</template>
