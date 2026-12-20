<script setup lang="ts">
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  ArrowUpRight,
  Download,
  Ellipsis,
  FolderOpen,
  FolderInput,
  Info,
  Pencil,
  Pin,
  PinOff,
  Trash2,
} from '@lucide/vue'
import {
  DropdownMenuRoot,
  DropdownMenuTrigger,
  DropdownMenuPortal,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from 'reka-ui'
import { api, type WorkspaceItem } from '@/api'
import { Button } from '@/components/ui/button'
import { activeDocument } from '@/features/editors/useDocument'
import { active } from '@/features/profiles/session'
import { documentRoute, folderRoute } from '@/navigation'
import { notice, run } from '@/ui/feedback'
import { useWorkspaceMenu } from './useWorkspaceMenu'
import { loadFolders } from './folders'
import ItemPropertiesDialog from './ItemPropertiesDialog.vue'
import { inBranch, leafOf } from './folderModel'
import { useItemProperties } from './useItemProperties'
import { movingItem, useFileActions } from './useFileActions'

const props = defineProps<{
  item: WorkspaceItem
  pinned?: boolean
  current?: boolean
  sidebar?: boolean
  depth?: number
}>()
const { t } = useI18n()
const router = useRouter()
const { changeFolder, changeDocument } = useFileActions()
const { menuOpen, point, contextMenu, updateMenu } = useWorkspaceMenu()
const { properties, showProperties, reveal } = useItemProperties(() => props.item)

function openItem() {
  const { folder, name } = props.item

  return router.push(name ? documentRoute(folder, name) : folderRoute(folder))
}

function changeItem(rename: boolean) {
  const { folder, name } = props.item

  if (name) {
    changeDocument(folder, name, rename)
  } else {
    changeFolder(folder, rename)
  }
}

function pinFolder() {
  return run(async () => {
    await api(active.value, {
      op: 'setFolderPinned',
      folder: props.item.folder,
      pinned: !props.pinned,
    })
    await loadFolders()
  })
}

function exportFolder() {
  return run(async () => {
    const profile = active.value

    const doc = activeDocument.location.value

    if (doc && inBranch(doc.folder, props.item.folder)) {
      await activeDocument.flush()
    }

    const filename = await api(profile, { op: 'exportFolder', folder: props.item.folder })

    notice.value = t('folderExported', { filename })
  })
}
</script>

<template>
  <div
    :class="[sidebar ? 'folder-row' : 'folder-entry', { current, 'menu-open': menuOpen }]"
    :style="sidebar ? { '--depth': depth } : undefined"
    @contextmenu.stop.prevent="contextMenu"
  >
    <DropdownMenuRoot :open="menuOpen" :modal="false" @update:open="updateMenu">
      <slot name="prefix" />
      <button
        type="button"
        class="item-link"
        data-sound="open"
        :aria-current="current ? 'page' : undefined"
        :title="item.name ?? item.folder"
        @click="openItem"
      >
        <slot />
      </button>
      <DropdownMenuTrigger as-child>
        <Button
          class="item-more"
          size="icon-xs"
          variant="ghost"
          :aria-label="t('itemActions', { name: item.name ?? leafOf(item.folder) })"
        >
          <Ellipsis />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuPortal>
        <DropdownMenuContent
          class="item-menu"
          data-ui-sounds
          :reference="point"
          :align="point ? 'start' : 'end'"
          :side-offset="4"
          :collision-padding="6"
        >
          <DropdownMenuItem data-sound="open" @select="openItem">
            <ArrowUpRight />
            {{ t('open') }}
          </DropdownMenuItem>
          <DropdownMenuItem @select="changeItem(true)">
            <Pencil />
            {{ t('rename') }}
          </DropdownMenuItem>
          <DropdownMenuItem @select="movingItem = item">
            <FolderInput />
            {{ t('moveTo') }}
          </DropdownMenuItem>
          <template v-if="!item.name">
            <DropdownMenuItem data-sound="pin" @select="pinFolder">
              <component :is="pinned ? PinOff : Pin" />
              {{ t(pinned ? 'unpin' : 'pin') }}
            </DropdownMenuItem>
            <DropdownMenuItem @select="exportFolder">
              <Download />
              {{ t('exportZip') }}
            </DropdownMenuItem>
          </template>
          <DropdownMenuItem @select="reveal">
            <FolderOpen />
            {{ t('revealItem') }}
          </DropdownMenuItem>
          <DropdownMenuItem @select="showProperties">
            <Info />
            {{ t('itemProperties') }}
          </DropdownMenuItem>
          <DropdownMenuSeparator class="menu-divider" />
          <DropdownMenuItem
            class="menu-delete"
            data-sound="caution"
            @select="changeItem(false)"
          >
            <Trash2 />
            {{ t('remove') }}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenuPortal>
    </DropdownMenuRoot>
    <ItemPropertiesDialog
      v-if="properties"
      :properties="properties"
      :document-name="item.name"
      @close="properties = undefined"
      @reveal="reveal"
    />
  </div>
</template>
