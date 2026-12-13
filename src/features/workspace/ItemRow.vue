<script setup lang="ts">
import { ref, shallowRef } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  ArrowUpRight,
  Download,
  Ellipsis,
  FolderOpen,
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
import { api, type ItemProperties, type WorkspaceItem } from '@/api'
import { Button } from '@/components/ui/button'
import { activeDocument } from '@/features/editors/useDocument'
import { active } from '@/features/profiles/session'
import { documentRoute, folderRoute } from '@/navigation'
import { notice, run } from '@/ui/feedback'
import { playUiSound } from '@/ui/sounds'
import { loadFolders } from './folders'
import ItemPropertiesDialog from './ItemPropertiesDialog.vue'
import { useFileActions } from './useFileActions'

const props = defineProps<{ item: WorkspaceItem; pinned?: boolean; current?: boolean }>()
const { t } = useI18n()
const router = useRouter()
const { changeFolder, changeDocument } = useFileActions()
const menuOpen = ref(false)
const point = shallowRef<{ getBoundingClientRect(): DOMRect }>()
const properties = shallowRef<ItemProperties>()

function contextMenu(event: MouseEvent) {
  playUiSound('menu')
  point.value =
    event.clientX || event.clientY
      ? { getBoundingClientRect: () => new DOMRect(event.clientX, event.clientY, 0, 0) }
      : undefined
  menuOpen.value = true
}

function updateMenu(open: boolean) {
  if (open) {
    playUiSound('menu')
  }

  point.value = undefined
  menuOpen.value = open
}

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

function flushItem() {
  const doc = activeDocument.location.value

  if (
    doc?.folder === props.item.folder &&
    (!props.item.name || doc.name === props.item.name)
  ) {
    return activeDocument.flush()
  }
}

function exportFolder() {
  return run(async () => {
    const profile = active.value

    await flushItem()
    const filename = await api(profile, { op: 'exportFolder', folder: props.item.folder })

    notice.value = t('folderExported', { filename })
  })
}

function showProperties() {
  return run(async () => {
    const profile = active.value

    await flushItem()
    properties.value = await api(profile, { op: 'properties', ...props.item })
  })
}

function reveal() {
  return run(() => api(active.value, { op: 'reveal', ...props.item }))
}
</script>

<template>
  <DropdownMenuRoot :open="menuOpen" :modal="false" @update:open="updateMenu">
    <div
      :class="[item.name ? 'doc-row' : 'folder-row', { current }]"
      @contextmenu.prevent="contextMenu"
    >
      <button
        type="button"
        class="item-link"
        data-sound="open"
        :aria-current="current ? 'page' : undefined"
        @click="openItem"
      >
        <slot />
      </button>
      <DropdownMenuTrigger as-child>
        <Button
          size="icon-xs"
          variant="ghost"
          :aria-label="t('itemActions', { name: item.name ?? item.folder })"
        >
          <Ellipsis />
        </Button>
      </DropdownMenuTrigger>
    </div>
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
</template>
