<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronRight, Folder as FolderIcon, FolderOpen, Pin } from '@lucide/vue'
import type { WorkspaceItem } from '@/api'
import { folderIndex, itemCount } from './folders'
import { breadcrumbs, inBranch, parentOf, visibleFolders } from './folderModel'
import ItemRow from './ItemRow.vue'

const props = defineProps<{ selected: string; moving?: WorkspaceItem }>()
const emit = defineEmits<{ select: [path: string] }>()
const { t } = useI18n()
const tree = ref<HTMLElement>()
const source = props.moving
const start = source ? (source.name ? source.folder : parentOf(source.folder)) : ''
const expanded = ref(new Set(breadcrumbs(start).map((crumb) => crumb.path)))
const rows = computed(() => visibleFolders(folderIndex.value.children, expanded.value))

watch(
  () => props.selected,
  async (path) => {
    for (const crumb of breadcrumbs(parentOf(path))) {
      expanded.value.add(crumb.path)
    }

    await nextTick()
    tree.value
      ?.querySelector('.current, .move-source')
      ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  },
  { immediate: true },
)

function revealSelected(element: Element) {
  element
    .querySelector('.current')
    ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
}

function toggle(path: string) {
  if (expanded.value.has(path)) {
    expanded.value.delete(path)
  } else {
    expanded.value.add(path)
  }
}

function disabled(path: string) {
  const item = props.moving

  if (!item) {
    return false
  }

  return item.name
    ? path === item.folder
    : path === parentOf(item.folder) || inBranch(path, item.folder)
}
</script>

<template>
  <div ref="tree" class="folder-tree">
    <TransitionGroup name="tree" @after-enter="revealSelected">
      <div
        class="tree-line"
        v-for="{ folder, depth, expandable } in rows"
        :key="folder.path"
      >
        <div
          v-if="moving"
          class="folder-row"
          :class="{
            current: selected === folder.path,
            'move-source': !selected && start === folder.path,
          }"
          :style="{ '--depth': depth }"
        >
          <button
            v-if="expandable"
            class="tree-toggle"
            :aria-expanded="expanded.has(folder.path)"
            :aria-label="folder.name"
            @click="toggle(folder.path)"
          >
            <ChevronRight />
          </button>
          <span v-else class="tree-toggle" />
          <button
            class="item-link"
            :disabled="disabled(folder.path)"
            :aria-pressed="selected === folder.path"
            :title="folder.path"
            @click="emit('select', folder.path)"
          >
            <FolderIcon />
            <span>{{ folder.name }}</span>
          </button>
        </div>
        <ItemRow
          v-else
          :item="{ folder: folder.path }"
          sidebar
          :depth="depth"
          :pinned="folder.pinned"
          :current="selected === folder.path"
        >
          <template #prefix>
            <button
              v-if="expandable"
              class="tree-toggle"
              :aria-expanded="expanded.has(folder.path)"
              :aria-label="folder.name"
              @click="toggle(folder.path)"
            >
              <ChevronRight />
            </button>
            <span v-else class="tree-toggle" />
          </template>
          <component :is="selected === folder.path ? FolderOpen : FolderIcon" />
          <span>{{ folder.name }}</span>
          <Pin
            v-if="folder.pinned"
            class="folder-pin"
            role="img"
            :aria-label="t('pinned')"
          />
          <small>{{ itemCount(folder) }}</small>
        </ItemRow>
      </div>
    </TransitionGroup>
  </div>
</template>
