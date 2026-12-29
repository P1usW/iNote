<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useEventListener } from '@vueuse/core'
import { Pin, Ellipsis, X, Undo2 } from '@lucide/vue'
import { extension, titleOf } from '@/api'
import { report } from '@/ui/feedback'
import { useRetained } from '@/ui/useRetained'
import { documentIcons } from './documentIcons'
import {
  layout,
  catalog,
  focusTab,
  closeTab,
  detach,
  detached,
  openDocs,
  moveTab,
  closed,
  reopen,
  selected,
} from './tabs'
import { owner, tidy, type Tab } from './tabModel'
import DocumentPage from '../editors/DocumentPage.vue'
import { currentDocument } from '../editors/useDocument'

const { t } = useI18n()
const host = ref<HTMLElement>()
const menu = ref<{ tab: Tab; x: number; y: number }>()
const { shown, release } = useRetained(menu)
const dragging = ref<Tab>()
const edge = ref<'left' | 'right' | 'top' | 'bottom'>()
const two = computed(() => layout.panes.length === 2)
const grid = computed(() => {
  const split = two.value
    ? 'minmax(0,' + layout.ratio + 'fr) 5px minmax(0,' + (1 - layout.ratio) + 'fr)'
    : 'minmax(0,1fr)'

  return layout.stacked ? { gridTemplateRows: split } : { gridTemplateColumns: split }
})

function slot(i: number) {
  return {
    gridColumn: layout.stacked ? 1 : 1 + i * 2,
    gridRow: layout.stacked ? 1 + i * 2 : 1,
  }
}

function position(uid: string) {
  return layout.panes.findIndex((p) => p.selected === uid)
}

function show(tab: Tab, e: MouseEvent) {
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()

  menu.value = {
    tab,
    x: Math.max(4, Math.min(innerWidth - 240, e.clientX || rect.left)),
    y: Math.max(4, Math.min(innerHeight - 365, e.clientY || rect.bottom)),
  }
}

function focus(id: string) {
  if (id !== selected.value) {
    const doc = openDocs.value.find((d) => d.uid.value === id)

    if (doc?.location.value) {
      layout.focus = owner(layout, id)
      currentDocument.value = doc
      focusTab(id).catch(report)
    }
  }
}

async function split(tab: Tab, stacked: boolean, first = false) {
  if (!two.value && layout.panes[0].tabs.length < 2) {
    return
  }

  layout.stacked = stacked

  if (!two.value) {
    await moveTab(tab, 1)
  }

  if (owner(layout, tab.uid) !== (first ? 0 : 1)) {
    layout.panes.reverse()
    layout.focus = 1 - layout.focus
  }

  await focusTab(tab.uid)
}

function resize(e: PointerEvent) {
  if (!e.buttons) {
    return
  }

  const rect = host.value!.getBoundingClientRect()

  layout.ratio = Math.max(
    0.2,
    Math.min(
      0.8,
      layout.stacked
        ? (e.clientY - rect.y) / rect.height
        : (e.clientX - rect.x) / rect.width,
    ),
  )
}

const actions = computed(() => {
  const tab = menu.value?.tab

  if (!tab) {
    return []
  }

  return [
    tab.pinned ? 'unpin' : 'pin',
    'left',
    'right',
    ...(two.value ? ['other', 'join'] : []),
    ...(two.value || layout.panes[0].tabs.length > 1 ? ['vertical', 'horizontal'] : []),
    detached ? 'attach' : 'detach',
    'close',
  ]
})

async function act(tab: Tab, action: string) {
  menu.value = undefined
  const i = owner(layout, tab.uid)
  const pane = layout.panes[i]
  const index = pane.tabs.indexOf(tab)

  switch (action) {
    case 'close':
      await closeTab(tab.uid)
      break
    case 'pin':
    case 'unpin':
      tab.pinned = !tab.pinned
      tidy(layout)
      break
    case 'left':
    case 'right':
      await moveTab(tab, i, Math.max(0, index + (action === 'left' ? -1 : 1)))
      break
    case 'other':
      await moveTab(tab, 1 - i)
      break
    case 'join':
      layout.panes[0].tabs.push(...layout.panes[1].tabs)
      layout.panes.length = 1
      layout.focus = 0
      tidy(layout)
      await moveTab(tab, 0)
      break
    case 'vertical':
    case 'horizontal':
      await split(tab, action === 'horizontal')
      break
    default:
      await detach(tab)
  }
}

function drag(tab: Tab, e: DragEvent) {
  dragging.value = tab
  e.dataTransfer?.setData('application/x-inote-tab', tab.uid)
}

function preview(e: DragEvent) {
  if (!dragging.value) {
    return
  }

  e.preventDefault()
  const b = host.value!.getBoundingClientRect()
  const x = (e.clientX - b.left) / b.width
  const y = (e.clientY - b.top) / b.height

  edge.value =
    y < 0.16
      ? 'top'
      : y > 0.84
        ? 'bottom'
        : x < 0.18
          ? 'left'
          : x > 0.82
            ? 'right'
            : undefined
}

function end() {
  dragging.value = undefined
  edge.value = undefined
}

function drop(i?: number, index?: number) {
  const tab = dragging.value
  const side = edge.value

  end()

  if (!tab) {
    return
  }

  if (i !== undefined) {
    moveTab(tab, i, index).catch(report)
  } else if (side) {
    split(
      tab,
      side === 'top' || side === 'bottom',
      side === 'left' || side === 'top',
    ).catch(report)
  }
}

useEventListener(window, 'pointerdown', () => {
  menu.value = undefined
})
useEventListener(window, 'keydown', (e) => {
  if (e.key === 'Escape') {
    menu.value = undefined
  }
})
</script>

<template>
  <div
    ref="host"
    class="desk"
    :style="grid"
    data-quiet
    @dragover="preview"
    @drop.prevent="drop()"
    @dragend="end"
  >
    <div
      v-for="(pane, i) in layout.panes"
      :key="i"
      class="desk-pane"
      :style="slot(i)"
      :class="{ focused: i === layout.focus }"
    >
      <nav
        class="tabs-row"
        :aria-label="t('system.tabs')"
        @dragover.stop.prevent="edge = undefined"
        @drop.stop.prevent="drop(i)"
      >
        <div
          v-for="(tab, j) in pane.tabs"
          :key="tab.uid"
          class="doc-tab"
          :class="{ chosen: pane.selected === tab.uid }"
          draggable="true"
          @dragstart="drag(tab, $event)"
          @drop.stop.prevent="drop(i, j)"
          @contextmenu.prevent="show(tab, $event)"
        >
          <button
            class="tab-title"
            :title="catalog.get(tab.uid)?.folder + '/' + catalog.get(tab.uid)?.name"
            @click="focusTab(tab.uid).catch(report)"
          >
            <Pin v-if="tab.pinned" />
            <component
              :is="documentIcons[extension(catalog.get(tab.uid)!.name)]"
              v-else-if="catalog.has(tab.uid)"
            />
            <span>
              {{
                catalog.has(tab.uid)
                  ? titleOf(catalog.get(tab.uid)!.name)
                  : openDocs.find((d) => d.uid.value === tab.uid)?.location.value?.name
              }}
            </span>
            <small
              :title="
                t(openDocs.find((d) => d.uid.value === tab.uid)?.status.value ?? 'saved')
              "
            >
              {{
                { saved: '✓', changed: '●', saving: '…', 'system.error': '!' }[
                  openDocs.find((d) => d.uid.value === tab.uid)?.status.value ?? 'saved'
                ]
              }}
            </small>
          </button>
          <button
            aria-haspopup="menu"
            :aria-label="t('system.tabs')"
            @click="show(tab, $event)"
          >
            <Ellipsis />
          </button>
          <button
            v-if="!tab.pinned"
            :aria-label="t('close')"
            @click="closeTab(tab.uid).catch(report)"
          >
            <X />
          </button>
        </div>
        <button
          v-if="closed.length"
          class="ml-auto"
          :title="t('system.reopen')"
          @click="reopen().catch(report)"
        >
          <Undo2 />
        </button>
      </nav>
    </div>
    <div
      v-for="doc in openDocs"
      v-show="position(doc.uid.value) >= 0"
      :key="doc.uid.value"
      class="desk-editor"
      :class="{ displayed: position(doc.uid.value) >= 0 }"
      :style="slot(Math.max(0, position(doc.uid.value)))"
      @pointerdown.capture="focus(doc.uid.value)"
      @focusin="focus(doc.uid.value)"
    >
      <DocumentPage :session-doc="doc" />
    </div>
    <div
      v-if="two"
      class="divider"
      :class="{ stacked: layout.stacked }"
      role="separator"
      tabindex="0"
      :aria-label="t('system.split')"
      :aria-orientation="layout.stacked ? 'horizontal' : 'vertical'"
      :aria-valuenow="Math.round(layout.ratio * 100)"
      @pointerdown="($event.target as HTMLElement).setPointerCapture($event.pointerId)"
      @pointermove="resize"
      @keydown.left.up.prevent="layout.ratio = Math.max(0.2, layout.ratio - 0.05)"
      @keydown.right.down.prevent="layout.ratio = Math.min(0.8, layout.ratio + 0.05)"
      @dblclick="layout.ratio = 0.5"
    />
    <div
      v-if="dragging"
      class="drop-overlay"
      :class="edge"
      @dragleave="edge = undefined"
    />
    <Transition name="float" @after-leave="release">
      <div
        v-if="menu && shown"
        class="tab-actions"
        role="menu"
        :style="{ left: shown.x + 'px', top: shown.y + 'px' }"
        @pointerdown.stop
      >
        <button
          v-for="action in actions"
          :key="action"
          role="menuitem"
          @click="act(shown.tab, action).catch(report)"
        >
          {{ t(action === 'close' ? 'close' : 'system.' + action) }}
        </button>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.desk {
  position: relative;
  display: grid;
  min-height: 0;
  min-width: 0;
  flex: 1;
  grid-template-rows: minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
}
.desk-pane {
  min-width: 0;
  align-self: start;
  z-index: 3;
}
.tabs-row,
.doc-tab,
.tab-title {
  display: flex;
  align-items: center;
  min-width: 0;
}
.tabs-row {
  height: 39px;
  background: var(--muted);
  overflow-x: auto;
  scrollbar-width: thin;
}
.doc-tab {
  height: 100%;
  padding: 0 6px;
  flex-shrink: 0;
  border-right: 1px solid var(--border);
  font-size: 12px;
  border-top: 2px solid transparent;
}
.chosen {
  background: var(--background);
}
.focused .chosen {
  border-top-color: var(--primary);
}
.tabs-row button {
  padding: 5px;
  border-radius: 4px;
  cursor: pointer;
}
.tabs-row button:hover,
.tab-actions button:hover {
  background: var(--accent);
}
.tabs-row :deep(svg) {
  height: 14px;
  width: 14px;
  flex: none;
}
.tab-title {
  gap: 7px;
  max-width: 205px;
}
.tab-title span {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
small {
  color: var(--muted-foreground);
}
.desk-editor {
  min-width: 0;
  min-height: 0;
  display: flex;
  overflow: auto;
  margin-top: 39px;
  isolation: isolate;
}
.desk-editor :deep(.doc-heading) {
  padding: 9px 16px;
}
.desk-editor :deep(.doc-heading h1) {
  font-size: 17px;
}
.divider {
  grid-column: 2;
  grid-row: 1;
  background: var(--border);
  cursor: col-resize;
  touch-action: none;
  z-index: 5;
}
.divider.stacked {
  grid-column: 1;
  grid-row: 2;
  cursor: row-resize;
}
.divider:hover,
.divider:focus-visible {
  background: var(--primary);
}
.tab-actions {
  position: fixed;
  z-index: 100;
  min-width: 220px;
  background: var(--popover);
  color: var(--popover-foreground);
  box-shadow: 0 8px 26px #0002;
  border: 1px solid var(--border);
  padding: 4px;
  border-radius: 10px;
  display: grid;
}
.tab-actions button {
  text-align: left;
  font-size: 13px;
  border-radius: 6px;
  padding: 8px 12px;
}
.drop-overlay {
  position: absolute;
  inset: 40px 0 0;
  z-index: 2;
}
.drop-overlay::after {
  content: '';
  position: absolute;
  border-radius: 12px;
  inset: 0;
  background: color-mix(in srgb, var(--primary) 12%, transparent);
  border: 2px dashed var(--primary);
  pointer-events: none;
  display: none;
}
.left::after,
.right::after,
.top::after,
.bottom::after {
  display: block;
}
.left::after {
  right: 50%;
}
.right::after {
  left: 50%;
}
.top::after {
  bottom: 50%;
}
.bottom::after {
  top: 50%;
}
</style>
