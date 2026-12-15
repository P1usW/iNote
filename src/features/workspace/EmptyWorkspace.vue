<script setup lang="ts">
import { FolderPlus, Plus } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import { useFileActions } from './useFileActions'

const { t } = useI18n()
const { createFolder } = useFileActions()
</script>

<template>
  <section class="empty-space">
    <div class="page-mark"><FolderPlus /></div>
    <h1>{{ t('noFolders') }}</h1>
    <p>{{ t('folderHint') }}</p>
    <Button @click="createFolder()">
      <Plus />
      {{ t('newFolder') }}
    </Button>
  </section>
</template>
