<script setup lang="ts">
import { useRetained } from '@/ui/useRetained'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, shallowRef, ref, watch } from 'vue'
import {
  VueFlow,
  Background,
  setupVueFlow,
  NodeChangeset,
  type Connection,
  type XYPosition,
} from '@xyflow/vue'
import { useEventListener } from '@vueuse/core'
import { words as w } from '@/i18n'
import { ownDocument } from './useDocument'
import { linkTargets, openLinked } from './studio/studio'
import { imageData } from './studio/media'
import { report } from '@/ui/feedback'
import DiagramExport from './DiagramExport.vue'
import '@xyflow/vue/style.css'
import {
  DropdownMenuRoot,
  DropdownMenuPortal,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from 'reka-ui'
import {
  Group,
  Ungroup,
  Type,
  Maximize,
  Trash2,
  Copy,
  ClipboardPaste,
  Undo2,
  Redo2,
  Grid2X2,
  Scissors,
  SquareDashed,
  ZoomIn,
  ZoomOut,
} from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import DiagramPalette from './DiagramPalette.vue'
import DiagramBlock from './DiagramBlock.vue'
import DiagramTextTools from './DiagramTextTools.vue'
import { copySelection, duplicateFragment, readSelection } from './diagramClipboard'
import { useDiagramHistory } from './useDiagramHistory'
import { useDiagramPan } from './useDiagramPan'
import {
  openDiagram,
  serializeDiagram,
  changeNodes,
  fitGroups,
  makeNode,
  makeEdge,
  defaultTextStyle,
  type TextStyle,
  type Kind,
  type FlowNode,
  type FlowEdge,
  type WireStyle,
} from './diagramModel'

const props = defineProps<{ initial: string; theme: 'light' | 'dark' }>()
const emit = defineEmits<{ change: [content: string] }>()
const { t } = useI18n()
const graph = openDiagram(props.initial)
const nodes = shallowRef(graph.nodes)
const edges = shallowRef(graph.edges)
const viewport = shallowRef(graph.viewport)
const canvas = ref<HTMLElement>()
const shell = ref<HTMLElement>()

const docSession = ownDocument()
const files = linkTargets(docSession.uid)
const flow = setupVueFlow<FlowNode, FlowEdge>({ id: docSession.uid.value })
const history = useDiagramHistory(nodes, edges)
const onContextClick = useDiagramPan(canvas, flow.panBy)
const gridVisible = ref(true)
const gridAction = computed(() => t(gridVisible.value ? 'hideGrid' : 'showGrid'))
const menu = shallowRef<{
  objects: boolean
  anchor: { getBoundingClientRect(): DOMRect }
  position: XYPosition
}>()
const { shown: displayMenu, release } = useRetained(menu)

const editingText = ref<string>()
const selectedNodes = computed(() => nodes.value.filter((n) => n.selected))
const selectedEdges = computed(() => edges.value.filter((edge) => edge.selected))
const selectedText = computed(() => {
  const [node] = selectedNodes.value

  return selectedNodes.value.length === 1 &&
    node.data.kind === 'text' &&
    !selectedEdges.value.length
    ? node
    : undefined
})
const canGroup = computed(
  () =>
    selectedNodes.value.length >= 2 &&
    selectedNodes.value.every((n) => n.data.kind !== 'group' && !n.data.groupId),
)
const selectedGroups = computed(() =>
  selectedNodes.value.filter((n) => n.data.kind === 'group'),
)
const selectedEdge = computed(() =>
  selectedEdges.value.length === 1 ? selectedEdges.value[0] : undefined,
)
const hasSelection = computed(
  () => !!selectedNodes.value.length || !!selectedEdges.value.length,
)
const toolbar = computed(() => [
  {
    label: 'copyObjects',
    key: 'Ctrl+C',
    icon: Copy,
    disabled: !hasSelection.value,
    run: copy,
  },
  {
    label: 'pasteObjects',
    key: 'Ctrl+V',
    icon: ClipboardPaste,
    disabled: false,
    run: () => paste(),
  },
  {
    label: 'undo',
    key: 'Ctrl+Z',
    icon: Undo2,
    disabled: !history.past.value.length,
    run: history.undo,
  },
  {
    label: 'redo',
    key: 'Ctrl+Shift+Z',
    icon: Redo2,
    disabled: !history.future.value.length,
    run: history.redo,
  },
])

const first = serializeDiagram(nodes.value, edges.value, viewport.value)

function read() {
  const content = serializeDiagram(nodes.value, edges.value, viewport.value)

  return first === content ? props.initial : content
}

const picker = ref<HTMLInputElement>()
const chosen = computed(() =>
  selectedNodes.value.length === 1 ? selectedNodes.value[0] : undefined,
)

function patch(data: { link?: string; width?: number }) {
  const node = chosen.value

  if (!node) {
    return
  }

  history.record('properties' + node.id)
  nodes.value = nodes.value.map((n) =>
    n === node ? { ...n, data: { ...n.data, ...data } } : n,
  )
}

async function picture(file?: File) {
  if (!file) {
    return
  }

  try {
    const src = await imageData(file)

    if (canvas.value) {
      await add('imageNode', src)
    }
  } catch (e) {
    report(e)
  }
}

function choosePicture(e: Event) {
  const el = e.target as HTMLInputElement
  const file = el.files?.[0]

  el.value = ''

  return picture(file)
}

useEventListener(window, 'paste', (e) => {
  if (!docSession.focused.value) {
    return
  }

  if (
    (e.target as Element)?.closest?.(
      'input,textarea, [role=combobox], [role=listbox],[contenteditable=true]',
    )
  ) {
    return
  }

  e.preventDefault()
  const file = e.clipboardData?.files[0]

  if (file) {
    return picture(file)
  }

  return paste()
})

defineExpose({ read })
watch(read, (content) => emit('change', content), { flush: 'post' })

function selectAll() {
  nodes.value = nodes.value.map((node) => ({ ...node, selected: true }))
  edges.value = edges.value.map((edge) => ({ ...edge, selected: true }))
}

function openMenu(
  event: MouseEvent | TouchEvent,
  target: 'canvas' | 'selection' | FlowNode,
) {
  if (!(event instanceof MouseEvent)) {
    return
  }

  onContextClick(event, () => {
    const { clientX: x, clientY: y } = event

    if (typeof target !== 'string' && !target.selected) {
      nodes.value = nodes.value.map((node) => ({
        ...node,
        selected: node.id === target.id,
      }))
      edges.value = edges.value.map((edge) => ({ ...edge, selected: false }))
    }

    menu.value = {
      objects: target !== 'canvas',
      anchor: { getBoundingClientRect: () => new DOMRect(x, y, 0, 0) },
      position: flow.screenToFlowPosition({ x, y }),
    }
  })
}

function toggleGrid() {
  gridVisible.value = !gridVisible.value
}

function styleText(textStyle: TextStyle) {
  const node = selectedText.value

  if (!node) {
    return
  }

  history.record()
  nodes.value = nodes.value.map((n) =>
    n.id === node.id ? { ...n, data: { ...n.data, textStyle } } : n,
  )
}

function add(kind: Kind, src?: string) {
  const rect = canvas.value!.getBoundingClientRect()
  const position = flow.screenToFlowPosition({
    x: rect.left + 42,
    y: rect.top + (kind === 'text' ? 96 : 60),
  })
  const startX = position.x
  const columns = Math.max(1, Math.floor((rect.width - 84) / (210 * viewport.value.zoom)))
  let slot = 0

  while (
    nodes.value.some(
      (n) =>
        n.data.kind !== 'group' &&
        position.x + 198 > n.position.x &&
        position.x < n.position.x + (n.measured?.width ?? 178) + 12 &&
        position.y + 84 > n.position.y &&
        position.y < n.position.y + (n.measured?.height ?? 72) + 12,
    )
  ) {
    slot++
    position.x = startX + (slot % columns) * 210

    if (slot % columns === 0) {
      position.y += 100
    }
  }

  const node = makeNode({
    id: crypto.randomUUID(),
    kind,
    ...position,
    label: kind === 'text' ? '' : t(kind),
    src,
    width: src ? 240 : undefined,
  })

  history.record()
  nodes.value = [
    ...nodes.value.map((n) => (n.selected ? { ...n, selected: false } : n)),
    { ...node, selected: true },
  ]
  edges.value = edges.value.map((e) => (e.selected ? { ...e, selected: false } : e))
  editingText.value = kind === 'text' ? node.id : undefined

  if (kind === 'text') {
    // The first free slot below the style panel can fall past the bottom of the canvas.
    const top = flow.flowToScreenPosition(position).y
    const bottom = top + 32 * viewport.value.zoom + 12

    if (bottom > rect.bottom) {
      return flow.panBy({ x: 0, y: rect.bottom - bottom })
    }
  }
}

function rename(id: string, label: string) {
  history.record('label:' + id)
  nodes.value = nodes.value.map((n) =>
    n.id === id ? { ...n, data: { ...n.data, label } } : n,
  )
}

function connect(c: Connection) {
  if (edges.value.some((e) => e.source === c.source && e.target === c.target)) {
    return
  }

  history.record()
  edges.value = [
    ...edges.value,
    makeEdge({
      id: crypto.randomUUID(),
      source: c.source,
      target: c.target,
      label: '',
      dashed: false,
      bidirectional: false,
    }),
  ]
}

function updateEdge(patch: Partial<WireStyle & { label: string }>) {
  history.record(patch.label === undefined ? undefined : 'edge:' + selectedEdge.value?.id)
  edges.value = edges.value.map((e) =>
    e.id === selectedEdge.value?.id
      ? { ...e, ...makeEdge({ ...e, ...e.data, ...patch }) }
      : e,
  )
}

function groupSelection() {
  if (!canGroup.value) {
    return
  }

  const group = makeNode({
    id: crypto.randomUUID(),
    kind: 'group',
    label: t('group'),
    x: 0,
    y: 0,
  })
  const members = nodes.value.map((n) =>
    n.selected ? { ...n, selected: false, data: { ...n.data, groupId: group.id } } : n,
  )

  history.record()
  nodes.value = fitGroups([...members, { ...group, selected: true }])
}

function ungroup() {
  remove(selectedGroups.value, [])
}

function removeSelected() {
  remove(selectedNodes.value, selectedEdges.value)
}

function remove(blocks: FlowNode[], wires: FlowEdge[]) {
  if (!blocks.length && !wires.length) {
    return
  }

  history.record()
  const ids = new Set(blocks.map((n) => n.id))
  const edgeIds = new Set(wires.map((e) => e.id))
  const changes = new NodeChangeset<FlowNode>()

  changes.add(blocks.map((n) => ({ type: 'remove' as const, id: n.id })))
  nodes.value = changeNodes(nodes.value, changes)
  edges.value = edges.value.filter(
    (e) => !edgeIds.has(e.id) && !ids.has(e.source) && !ids.has(e.target),
  )
}

function onNodesChange(changes: NodeChangeset<FlowNode>) {
  const positions = changes.getByType('position')

  if (
    positions.some(({ id, position }) => {
      const before = nodes.value.find((n) => n.id === id)?.position

      return position && before && (before.x !== position.x || before.y !== position.y)
    })
  ) {
    history.record('drag')
  }

  nodes.value = changeNodes(nodes.value, changes)
}

function copy() {
  return copySelection(nodes.value, edges.value)?.written
}

function cut() {
  const copied = copySelection(nodes.value, edges.value)

  if (!copied) {
    return
  }

  // The fragment is already in the local clipboard, even while the system write is pending.
  remove(
    nodes.value.filter((node) => copied.ids.has(node.id)),
    [],
  )

  return copied.written
}

let lastPaste = ''
let pasteCount = 0

function pastePosition(rect: DOMRect, left: number, top: number, signature: string) {
  pasteCount = signature === lastPaste ? pasteCount + 1 : 1
  lastPaste = signature

  const origin = flow.screenToFlowPosition({ x: rect.left, y: rect.top })
  const corner = flow.screenToFlowPosition({ x: rect.right, y: rect.bottom })
  const offset = (24 * pasteCount) / viewport.value.zoom
  const x = left < origin.x || left > corner.x ? origin.x : left
  const y = top < origin.y || top > corner.y ? origin.y : top

  return { x: x + offset, y: y + offset }
}

async function paste(position?: XYPosition) {
  const fragment = await readSelection()
  const rect = canvas.value?.getBoundingClientRect()

  if (!fragment || !rect) {
    return
  }

  const left = fragment.nodes.reduce((min, n) => Math.min(min, n.x), Infinity)
  const top = fragment.nodes.reduce((min, n) => Math.min(min, n.y), Infinity)
  const { x, y } = position ?? pastePosition(rect, left, top, JSON.stringify(fragment))
  const clones = duplicateFragment(fragment, x - left, y - top)

  history.record()
  nodes.value = [
    ...nodes.value.map((n) => (n.selected ? { ...n, selected: false } : n)),
    ...clones.nodes,
  ]
  edges.value = [
    ...edges.value.map((e) => (e.selected ? { ...e, selected: false } : e)),
    ...clones.edges,
  ]
}

const arrows: Record<string, { x: number; y: number }> = {
  ArrowUp: { x: 0, y: 32 },
  ArrowDown: { x: 0, y: -32 },
  ArrowLeft: { x: 32, y: 0 },
  ArrowRight: { x: -32, y: 0 },
}

useEventListener(
  window,
  'keydown',
  (event: KeyboardEvent) => {
    if (!docSession.focused.value) {
      return
    }

    const target = event.target

    if (
      event.defaultPrevented ||
      event.isComposing ||
      event.altKey ||
      !(target instanceof Element) ||
      (target !== document.body && !shell.value?.contains(target)) ||
      target.closest(
        'input, textarea, [role=combobox], [role=listbox], [contenteditable="true"], [role="menu"], [role="dialog"]',
      )
    ) {
      return
    }

    const command = event.ctrlKey || event.metaKey
    let action

    if (command && !event.shiftKey && event.code === 'KeyA') {
      action = selectAll
    } else if (
      command &&
      !event.shiftKey &&
      event.code === 'KeyX' &&
      selectedNodes.value.length
    ) {
      action = cut
    } else if (
      command &&
      !event.shiftKey &&
      event.code === 'KeyC' &&
      hasSelection.value
    ) {
      action = copy
    } else if (command && event.code === 'KeyZ') {
      action = event.shiftKey ? history.redo : history.undo
    } else if (
      !command &&
      !event.shiftKey &&
      (event.key === 'Delete' || event.key === 'Backspace')
    ) {
      action = removeSelected
    } else if (!command && !event.shiftKey && Object.hasOwn(arrows, event.key)) {
      action = () => flow.panBy(arrows[event.key]!)
    }

    if (action) {
      event.preventDefault()
      event.stopPropagation()

      return action()
    }
  },
  { capture: true },
)
</script>

<template>
  <div
    ref="shell"
    class="graph-shell"
    @pointerdown.capture="history.endBatch"
    @focusout="history.endBatch"
  >
    <div class="editor-tools">
      <DiagramPalette @add="add" />
      <input
        ref="picker"
        hidden
        type="file"
        accept="image/png,image/jpeg,image/webp"
        @change="choosePicture"
      />
      <Button size="sm" variant="outline" @click="picker?.click()">{{ w.image }}</Button>
      <DiagramExport :nodes="nodes" :edges="edges" />
      <Button size="sm" variant="outline" @click="add('text')">
        <Type />
        {{ t('text') }}
      </Button>
      <Button v-if="selectedGroups.length" size="sm" variant="ghost" @click="ungroup">
        <Ungroup />
        {{ t('ungroup') }}
      </Button>
      <span v-else :title="t('groupHint')">
        <Button size="sm" variant="ghost" :disabled="!canGroup" @click="groupSelection">
          <Group />
          {{ t('groupSelection') }}
        </Button>
      </span>
      <span class="spacer"></span>
      <Button
        v-for="action in toolbar"
        :key="action.label"
        size="icon-sm"
        variant="ghost"
        :aria-label="t(action.label)"
        :title="t(action.label) + ' (' + action.key + ')'"
        :disabled="action.disabled"
        @click="action.run"
      >
        <component :is="action.icon" />
      </Button>
      <Button
        size="icon-sm"
        variant="ghost"
        :aria-label="t('deleteBlock')"
        :title="t('deleteBlock') + ' (Del)'"
        @click="removeSelected"
      >
        <Trash2 />
      </Button>
      <Button
        size="icon-sm"
        variant="ghost"
        :aria-label="gridAction"
        :title="gridAction"
        :aria-pressed="gridVisible"
        @click="toggleGrid"
      >
        <Grid2X2 />
      </Button>
      <Button
        size="icon-sm"
        variant="ghost"
        :aria-label="t('fit')"
        :title="t('fit')"
        @click="flow.fitView()"
      >
        <Maximize />
      </Button>
    </div>
    <div v-if="chosen" class="studio-bar text-xs">
      <label v-if="chosen.data.kind === 'imageNode'">
        {{ w.width }}
        <input
          type="range"
          min="32"
          max="2000"
          :value="chosen.data.width"
          @input="patch({ width: Number(($event.target as HTMLInputElement).value) })"
        />
      </label>
      <AppSelect
        :model-value="chosen.data.link || ''"
        style="max-width: 320px"
        @change="patch({ link: $event })"
        :options="[
          { value: '', label: w.link },
          ...files.map((f) => ({ value: f.uid, label: f.title })),
        ]"
      />
      <button v-if="chosen.data.link" @click="openLinked(chosen.data.link)">
        {{ files.some((f) => f.uid === chosen?.data.link) ? w.open : w.missing }}
      </button>
    </div>
    <div v-if="selectedEdge" class="diagram-edge-tools">
      <label>
        {{ t('edgeLabel') }}
        <input
          :value="selectedEdge.label"
          @input="updateEdge({ label: ($event.target as HTMLInputElement).value })"
        />
      </label>
      <label>
        {{ t('lineStyle') }}
        <AppSelect
          :aria-label="t('lineStyle')"
          :model-value="selectedEdge.data.dashed ? 'dashed' : 'solid'"
          @change="
            updateEdge({
              dashed: $event === 'dashed',
            })
          "
          :options="[
            { value: 'solid', label: t('solid') },
            { value: 'dashed', label: t('dashed') },
          ]"
        />
      </label>
      <label>
        {{ t('direction') }}
        <AppSelect
          :aria-label="t('direction')"
          :model-value="selectedEdge.data.bidirectional ? 'both' : 'one'"
          @change="
            updateEdge({
              bidirectional: $event === 'both',
            })
          "
          :options="[
            { value: 'one', label: t('oneWay') },
            { value: 'both', label: t('twoWay') },
          ]"
        />
      </label>
    </div>
    <div class="canvas">
      <div ref="canvas" class="diagram-surface">
        <VueFlow
          :nodes="nodes"
          @nodes-change="onNodesChange"
          v-model:edges="edges"
          :default-viewport="graph.viewport"
          :force-color-mode="theme"
          :elevate-nodes-on-select="false"
          :delete-key-code="null"
          :pan-on-drag="[1]"
          :selection-on-drag="true"
          :pane-drag-threshold="4"
          :pan-on-scroll="true"
          :zoom-on-scroll="false"
          :zoom-activation-key-code="null"
          @pane-context-menu="openMenu($event, 'canvas')"
          @node-context-menu="openMenu($event.event, $event.node)"
          @selection-context-menu="openMenu($event.event, 'selection')"
          @connect="connect"
          @viewport-change="viewport = $event"
        >
          <Background v-if="gridVisible" />
          <template #node-block="{ id, data, selected, width }">
            <DiagramBlock
              :kind="data.kind"
              :src="data.src"
              :width="data.width"
              :label="data.label"
              :text-style="data.textStyle"
              :selected="selected"
              :editing="editingText === id && !!width"
              @rename="rename(id, $event)"
              @edit="editingText = id"
              @finish="editingText = undefined"
            />
          </template>
        </VueFlow>
      </div>
      <p v-if="!nodes.length" class="canvas-hint">{{ t('canvasHint') }}</p>
      <DiagramTextTools
        v-if="selectedText"
        :key="selectedText.id"
        :text-style="selectedText.data.textStyle ?? defaultTextStyle"
        @change="styleText"
      />
    </div>
    <DropdownMenuRoot :open="!!menu" :modal="false" @update:open="menu = undefined">
      <DropdownMenuPortal v-if="displayMenu">
        <DropdownMenuContent
          @after-leave="release"
          class="item-menu"
          :reference="displayMenu.anchor"
          align="start"
          :side-offset="4"
          :collision-padding="6"
        >
          <template v-if="displayMenu?.objects">
            <DropdownMenuItem @select="cut">
              <Scissors />
              {{ t('cut') }}
            </DropdownMenuItem>
            <DropdownMenuItem @select="copy">
              <Copy />
              {{ t('copy') }}
            </DropdownMenuItem>
          </template>
          <DropdownMenuItem v-else :disabled="!nodes.length" @select="selectAll">
            <SquareDashed />
            {{ t('selectAll') }}
          </DropdownMenuItem>
          <DropdownMenuItem @select="paste(displayMenu?.position)">
            <ClipboardPaste />
            {{ t('paste') }}
          </DropdownMenuItem>
          <DropdownMenuSeparator class="menu-divider" />
          <DropdownMenuItem
            v-if="displayMenu?.objects"
            class="menu-delete"
            @select="removeSelected"
          >
            <Trash2 />
            {{ t('remove') }}
          </DropdownMenuItem>
          <template v-else>
            <DropdownMenuItem @select="flow.zoomIn()">
              <ZoomIn />
              {{ t('zoomIn') }}
            </DropdownMenuItem>
            <DropdownMenuItem @select="flow.zoomOut()">
              <ZoomOut />
              {{ t('zoomOut') }}
            </DropdownMenuItem>
            <DropdownMenuItem @select="toggleGrid">
              <Grid2X2 />
              {{ gridAction }}
            </DropdownMenuItem>
          </template>
        </DropdownMenuContent>
      </DropdownMenuPortal>
    </DropdownMenuRoot>
  </div>
</template>
