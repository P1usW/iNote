<script setup lang="ts">
import { computed } from 'vue'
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
import ItemRow from './ItemRow.vue'
import { folders } from './folders'
import { useFileActions } from './useFileActions'

const props = defineProps<{ folderName: string }>()
const folder = computed(() => folders.value.find((f) => f.name === props.folderName))
const { t } = useI18n()
const { changeFolder, createDocument } = useFileActions()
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
        data-sound="caution"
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
    <ItemRow
      v-for="name in folder.documents"
      :key="name"
      :item="{ folder: folder.name, name }"
    >
      <component :is="icons[extension(name)]" />
      <span>{{ titleOf(name) }}</span>
      <small>{{ t(documentKinds[extension(name)].label) }}</small>
    </ItemRow>
  </section>
</template>
