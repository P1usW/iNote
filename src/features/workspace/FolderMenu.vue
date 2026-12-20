<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useEventListener } from '@vueuse/core'
import {
  ArrowDownAZ,
  ArrowUpDown,
  CalendarDays,
  Check,
  ChevronDown,
  ChevronRight,
  Columns2,
  Grid2x2,
  Info,
  LayoutList,
  LayoutPanelTop,
  List,
  Plus,
  Square,
  Table2,
} from '@lucide/vue'
import {
  DropdownMenuRoot,
  DropdownMenuTrigger,
  DropdownMenuPortal,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubTrigger,
  DropdownMenuSubContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuItemIndicator,
} from 'reka-ui'
import { api, type Folder, type FolderPreferences, type FolderView } from '@/api'
import { Button } from '@/components/ui/button'
import { active } from '@/features/profiles/session'
import { busy, run } from '@/ui/feedback'
import { playUiSound } from '@/ui/sounds'
import CreateOptions from './CreateOptions.vue'
import ItemPropertiesDialog from './ItemPropertiesDialog.vue'
import { useItemProperties } from './useItemProperties'
import { useWorkspaceMenu } from './useWorkspaceMenu'

const props = defineProps<{ folder: Folder }>()
const { t } = useI18n()
const { menuOpen, point, contextMenu, updateMenu } = useWorkspaceMenu()
const { properties, showProperties, reveal } = useItemProperties(() => ({
  folder: props.folder.path,
}))
const viewIcons = {
  huge: Square,
  large: Square,
  medium: Square,
  small: Grid2x2,
  list: List,
  table: Table2,
  tiles: Columns2,
  content: LayoutList,
} satisfies Record<FolderView, typeof Square>
const views = Object.keys(viewIcons) as FolderView[]
const sorts = { date: CalendarDays, name: ArrowDownAZ }

defineExpose({ contextMenu })

function change(patch: Partial<FolderPreferences>) {
  const folder = props.folder
  const preferences = { ...folder.preferences, ...patch }

  playUiSound('select')

  return run(async () => {
    await api(active.value, {
      op: 'setFolderPreferences',
      folder: folder.path,
      preferences,
    })
    folder.preferences = preferences
  })
}

useEventListener(window, 'keydown', (event) => {
  if (
    !event.ctrlKey ||
    !event.shiftKey ||
    event.altKey ||
    event.metaKey ||
    event.defaultPrevented ||
    event.repeat ||
    busy.value ||
    !/^Digit[1-8]$/.test(event.code) ||
    document.querySelector('[role="dialog"], [role="menu"]') ||
    (event.target instanceof Element &&
      event.target.closest(
        'input,textarea,[role=combobox],[role=listbox],[contenteditable="true"]',
      ))
  ) {
    return
  }

  event.preventDefault()

  return change({ view: views[Number(event.code.slice(-1)) - 1] })
})
</script>

<template>
  <DropdownMenuRoot :open="menuOpen" :modal="false" @update:open="updateMenu">
    <DropdownMenuTrigger as-child>
      <Button
        variant="outline"
        :aria-label="t('folderOptions')"
        :title="t('folderOptions')"
      >
        <component :is="viewIcons[folder.preferences.view]" />
        <ChevronDown class="size-3" />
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
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>
            <LayoutPanelTop />
            {{ t('folderView') }}
            <ChevronRight class="ml-auto" />
          </DropdownMenuSubTrigger>
          <DropdownMenuPortal>
            <DropdownMenuSubContent
              class="item-menu"
              data-ui-sounds
              :side-offset="4"
              :collision-padding="6"
            >
              <DropdownMenuRadioGroup :model-value="folder.preferences.view">
                <DropdownMenuRadioItem
                  v-for="(view, index) in views"
                  :key="view"
                  :value="view"
                  @select="change({ view })"
                >
                  <span class="view-symbol">
                    <component :is="viewIcons[view]" :class="'symbol-' + view" />
                  </span>
                  {{ t('views.' + view) }}
                  <kbd>Ctrl+Shift+{{ index + 1 }}</kbd>
                  <DropdownMenuItemIndicator><Check /></DropdownMenuItemIndicator>
                </DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </DropdownMenuSubContent>
          </DropdownMenuPortal>
        </DropdownMenuSub>
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>
            <ArrowUpDown />
            {{ t('folderSort') }}
            <ChevronRight class="ml-auto" />
          </DropdownMenuSubTrigger>
          <DropdownMenuPortal>
            <DropdownMenuSubContent
              class="item-menu"
              data-ui-sounds
              :side-offset="4"
              :collision-padding="6"
            >
              <DropdownMenuRadioGroup :model-value="folder.preferences.sort">
                <DropdownMenuRadioItem
                  v-for="(icon, sort) in sorts"
                  :key="sort"
                  :value="sort"
                  @select="change({ sort })"
                >
                  <component :is="icon" />
                  {{ t('sortBy.' + sort) }}
                  <DropdownMenuItemIndicator><Check /></DropdownMenuItemIndicator>
                </DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </DropdownMenuSubContent>
          </DropdownMenuPortal>
        </DropdownMenuSub>
        <DropdownMenuSeparator class="menu-divider" />
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>
            <Plus />
            {{ t('create') }}
            <ChevronRight class="ml-auto" />
          </DropdownMenuSubTrigger>
          <DropdownMenuPortal>
            <DropdownMenuSubContent
              class="item-menu"
              data-ui-sounds
              :side-offset="4"
              :collision-padding="6"
            >
              <CreateOptions :path="folder.path" />
            </DropdownMenuSubContent>
          </DropdownMenuPortal>
        </DropdownMenuSub>
        <DropdownMenuSeparator class="menu-divider" />
        <DropdownMenuItem @select="showProperties">
          <Info />
          {{ t('itemProperties') }}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
  <ItemPropertiesDialog
    v-if="properties"
    :properties="properties"
    @close="properties = undefined"
    @reveal="reveal"
  />
</template>
