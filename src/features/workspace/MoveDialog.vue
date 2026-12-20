<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Folders } from '@lucide/vue'
import type { WorkspaceItem } from '@/api'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { busy, dismissFeedback, error, errorText } from '@/ui/feedback'
import { usePageAction } from '@/ui/pageActions'
import FolderTree from './FolderTree.vue'
import { parentOf } from './folderModel'
import { movingItem, useFileActions } from './useFileActions'

const props = defineProps<{ item: WorkspaceItem; open: boolean }>()
const emit = defineEmits<{ closed: [] }>()
const destination = ref<string>()
const { t } = useI18n()
const { moveItem } = useFileActions()
const execute = usePageAction()

dismissFeedback()

function close() {
  if (!busy.value) {
    dismissFeedback()
    movingItem.value = undefined
  }
}

function move() {
  const path = destination.value

  if (path !== undefined) {
    return execute(() => moveItem(props.item, path), true)
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="close">
    <DialogContent
      @close-auto-focus="emit('closed')"
      data-ui-sounds
      class="sm:max-w-md max-h-[92vh] overflow-auto"
    >
      <DialogHeader>
        <DialogTitle>{{ t('moveTo') }}</DialogTitle>
        <DialogDescription class="break-all max-h-20 overflow-auto">
          {{ item.name ? item.folder + '/' + item.name : item.folder }}
        </DialogDescription>
      </DialogHeader>
      <div class="move-tree folder-nav">
        <button
          v-if="!item.name"
          class="move-root"
          :class="{ current: destination === '' }"
          :disabled="!parentOf(item.folder)"
          @click="destination = ''"
        >
          <Folders />
          {{ t('workspace') }}
        </button>
        <FolderTree
          :selected="destination ?? ''"
          :moving="item"
          @select="destination = $event"
        />
      </div>
      <p v-if="error" role="alert" class="form-error">{{ errorText }}</p>
      <DialogFooter>
        <Button variant="outline" :disabled="busy" @click="close">
          {{ t('cancel') }}
        </Button>
        <Button :disabled="busy || destination === undefined" @click="move">
          {{ t('move') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
