<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ChevronDown,
  Folder as FolderIcon,
  FolderOpen,
  Pencil,
  Pin,
  Plus,
  Trash2,
} from '@lucide/vue'
import {
  DropdownMenuRoot,
  DropdownMenuTrigger,
  DropdownMenuContent,
  DropdownMenuPortal,
} from 'reka-ui'
import { Button } from '@/components/ui/button'
import { documentKinds, extension, titleOf, type DocumentEntry } from '@/api'
import { leaveGrid } from '@/ui/motion'
import { playUiSound } from '@/ui/sounds'
import CreateOptions from './CreateOptions.vue'
import FolderMenu from './FolderMenu.vue'
import ItemRow from './ItemRow.vue'
import { documentIcons } from './documentIcons'
import { folderIndex, itemCount } from './folders'
import { compareItems } from './folderModel'
import { formatSize } from './formatSize'
import { useFileActions } from './useFileActions'

const props = defineProps<{ folderName: string }>()
const { t, locale } = useI18n()
const { changeFolder } = useFileActions()
const leaving = ref(0)
const menu = ref<InstanceType<typeof FolderMenu>>()
const folder = computed(() => folderIndex.value.byPath.get(props.folderName))
const view = computed(() => folder.value?.preferences.view)
const detailed = computed(() => view.value === 'content' || view.value === 'table')
const dateFormat = computed(
  () => new Intl.DateTimeFormat(locale.value, { dateStyle: 'short', timeStyle: 'short' }),
)
const entries = computed(() => {
  const parent = folder.value

  if (!parent) {
    return []
  }

  const { children, collator } = folderIndex.value
  const nested = (children.get(parent.path) ?? []).map((child) => ({
    item: { folder: child.path },
    title: child.name,
    icon: FolderIcon,
    pinned: child.pinned,
    type: 'folderType',
    createdAt: child.createdAt,
    size: null,
    count: itemCount(child),
  }))
  const documents = [...parent.documents]
    .sort(compareItems<DocumentEntry>(parent.preferences.sort, collator, titleOf))
    .map((doc) => {
      const ext = extension(doc.name)

      return {
        item: { folder: parent.path, name: doc.name },
        title: titleOf(doc.name),
        icon: documentIcons[ext],
        pinned: false,
        type: documentKinds[ext].label,
        createdAt: doc.createdAt,
        size: doc.size,
        count: null,
      }
    })

  return [...nested, ...documents]
})

function leaveEntry(el: Element) {
  leaving.value++
  leaveGrid(el)
}

function onContextMenu(event: MouseEvent) {
  if (
    event.target instanceof Element &&
    !event.target.closest('button, input, a, .folder-entry')
  ) {
    menu.value?.contextMenu(event)
  }
}
</script>

<template>
  <section
    v-if="folder"
    :key="folder.path"
    class="folder-page"
    @contextmenu.prevent="onContextMenu"
  >
    <div class="folder-inner">
      <div class="page-title">
        <div class="page-mark"><FolderOpen /></div>
        <h1 :title="folder.path">{{ folder.name }}</h1>
        <Button
          variant="ghost"
          size="icon-sm"
          :aria-label="t('rename')"
          @click="changeFolder(folder.path, true)"
        >
          <Pencil />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          :aria-label="t('remove')"
          data-sound="caution"
          @click="changeFolder(folder.path, false)"
        >
          <Trash2 />
        </Button>
      </div>
      <div class="actions">
        <DropdownMenuRoot @update:open="(open) => open && playUiSound('menu')">
          <DropdownMenuTrigger as-child>
            <Button>
              <Plus />
              {{ t('create') }}
              <ChevronDown class="size-3" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuPortal>
            <DropdownMenuContent
              class="item-menu"
              data-ui-sounds
              align="start"
              :side-offset="4"
              :collision-padding="6"
            >
              <CreateOptions :path="folder.path" />
            </DropdownMenuContent>
          </DropdownMenuPortal>
        </DropdownMenuRoot>
        <span class="spacer" />
        <small class="muted">{{ t('itemCount', { count: entries.length }) }}</small>
        <FolderMenu ref="menu" :folder="folder" />
      </div>
      <div class="folder-entries" :data-view="view">
        <div v-if="view === 'table' && (entries.length || leaving)" class="entry-head">
          <span>{{ t('name') }}</span>
          <span>{{ t('fileType') }}</span>
          <span>{{ t('dateCreated') }}</span>
          <span class="entry-size">{{ t('fileSize') }}</span>
        </div>
        <TransitionGroup
          name="grid"
          @before-leave="leaveEntry"
          @after-leave="leaving--"
          @leave-cancelled="leaving--"
        >
          <ItemRow
            v-for="entry in entries"
            :key="entry.type + ':' + entry.title"
            :item="entry.item"
            :pinned="entry.pinned"
          >
            <span class="entry-main">
              <component :is="entry.icon" class="entry-icon" :data-kind="entry.type" />
              <span class="entry-name">{{ entry.title }}</span>
              <Pin
                v-if="entry.pinned"
                class="entry-pin"
                role="img"
                :aria-label="t('pinned')"
              />
            </span>
            <span
              v-if="detailed || view === 'tiles'"
              class="entry-type"
              :title="t(entry.type)"
            >
              {{ t(entry.type) }}
            </span>
            <span v-if="detailed" class="entry-date">
              {{
                entry.createdAt === null
                  ? t('unavailable')
                  : dateFormat.format(entry.createdAt)
              }}
            </span>
            <span v-if="detailed || view === 'tiles'" class="entry-size">
              {{
                entry.size === null
                  ? view === 'table'
                    ? '—'
                    : t('itemCount', { count: entry.count })
                  : formatSize(entry.size, locale)
              }}
            </span>
          </ItemRow>
        </TransitionGroup>
      </div>
      <Transition name="float">
        <div v-if="!entries.length && !leaving" class="empty-list">
          <FolderOpen />
          <h2>{{ t('emptyFolder') }}</h2>
          <p>{{ t('emptyHint') }}</p>
        </div>
      </Transition>
    </div>
  </section>
</template>
