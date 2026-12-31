<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { FolderPlus } from '@lucide/vue'
import { DropdownMenuItem, DropdownMenuSeparator } from 'reka-ui'
import { documentKinds } from '@/api'
import { documentIcons } from './documentIcons'
import { useFileActions } from './useFileActions'

defineProps<{ path: string }>()
const { t } = useI18n()
const { createFolder, createDocument } = useFileActions()
</script>

<template>
  <DropdownMenuItem @select="createFolder(path)">
    <FolderPlus />
    {{ t('folderType') }}
  </DropdownMenuItem>
  <DropdownMenuSeparator class="menu-divider" />
  <DropdownMenuItem
    v-for="(kind, ext) in documentKinds"
    :key="ext"
    @select="createDocument(path, ext)"
  >
    <component :is="documentIcons[ext]" />
    {{ t(ext === '.pdf.json' ? kind.create : kind.label) }}
  </DropdownMenuItem>
</template>
