<script setup lang="ts">
import { shallowRef, ref, watch } from 'vue'
import {
  VueFlow,
  Background,
  Handle,
  Position,
  MarkerType,
  setupVueFlow,
  type Connection,
  type Edge,
  type Node,
  type Viewport,
} from '@xyflow/vue'
import '@xyflow/vue/style.css'
import { Server, Database, Layers, Maximize, Trash2 } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'

type Kind = 'service' | 'database' | 'queue'
type Block = { id: string; kind: Kind; label: string; x: number; y: number }
type Wire = { id: string; source: string; target: string }
interface Diagram {
  version: 1
  nodes: Block[]
  edges: Wire[]
  viewport: Viewport
}
type FlowNode = Node<{ label: string; kind: Kind }, 'block'>

const props = defineProps<{ initial: string; theme: 'light' | 'dark' }>()
const emit = defineEmits<{ change: [content: string] }>()
const { t } = useI18n()
const graph: Diagram = JSON.parse(props.initial)
const icons = { service: Server, database: Database, queue: Layers }
const kinds: Kind[] = ['service', 'database', 'queue']
const nodes = shallowRef<FlowNode[]>(
  graph.nodes.map((n) => ({
    id: n.id,
    type: 'block',
    position: { x: n.x, y: n.y },
    data: { kind: n.kind, label: n.label },
  })),
)
const arrow = { type: MarkerType.ArrowClosed }
const edges = shallowRef<Edge[]>(graph.edges.map((e) => ({ ...e, markerEnd: arrow })))
const viewport = shallowRef(graph.viewport)
const canvas = ref<HTMLElement>()
const flow = setupVueFlow<FlowNode>()

function read() {
  const value: Diagram = {
    version: 1,
    nodes: nodes.value.map((n) => ({
      id: n.id,
      kind: n.data.kind,
      label: n.data.label,
      ...n.position,
    })),
    edges: edges.value.map(({ id, source, target }) => ({
      id,
      source,
      target,
    })),
    viewport: viewport.value,
  }

  return JSON.stringify(value)
}

defineExpose({ read })
watch([nodes, edges, viewport], () => emit('change', read()), { flush: 'post' })

function add(kind: Kind) {
  const rect = canvas.value!.getBoundingClientRect()
  const position = flow.screenToFlowPosition({
    x: rect.left + 42,
    y: rect.top + 60,
  })
  const startX = position.x
  const columns = Math.max(1, Math.floor((rect.width - 84) / (210 * viewport.value.zoom)))
  let slot = 0

  while (
    nodes.value.some(
      (n) =>
        Math.abs(n.position.x - position.x) < 198 &&
        Math.abs(n.position.y - position.y) < 84,
    )
  ) {
    slot++
    position.x = startX + (slot % columns) * 210

    if (slot % columns === 0) {
      position.y += 100
    }
  }

  nodes.value = [
    ...nodes.value,
    {
      id: crypto.randomUUID(),
      type: 'block',
      position,
      data: { kind, label: t(kind) },
    },
  ]
}

function rename(id: string, label: string) {
  nodes.value = nodes.value.map((n) =>
    n.id === id ? { ...n, data: { ...n.data, label } } : n,
  )
}

function connect(c: Connection) {
  if (edges.value.some((e) => e.source === c.source && e.target === c.target)) {
    return
  }

  edges.value = [
    ...edges.value,
    {
      id: crypto.randomUUID(),
      source: c.source,
      target: c.target,
      markerEnd: arrow,
    },
  ]
}

function removeSelected() {
  return flow.deleteElements({
    nodes: nodes.value.filter((n) => n.selected),
    edges: edges.value.filter((e) => e.selected),
  })
}
</script>

<template>
  <div class="graph-shell">
    <div class="editor-tools">
      <Button
        v-for="kind in kinds"
        :key="kind"
        size="sm"
        variant="outline"
        @click="add(kind)"
      >
        <component :is="icons[kind]" />
        {{ t(kind) }}
      </Button>
      <span class="spacer"></span>
      <Button
        size="icon-sm"
        variant="ghost"
        :aria-label="t('deleteBlock')"
        :title="t('deleteBlock')"
        @click="removeSelected"
      >
        <Trash2 />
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
    <div ref="canvas" class="canvas">
      <VueFlow
        v-model:nodes="nodes"
        v-model:edges="edges"
        :default-viewport="graph.viewport"
        :color-mode="theme"
        @connect="connect"
        @viewport-change="viewport = $event"
      >
        <Background />
        <template #node-block="{ id, data, selected }">
          <div class="block" :class="{ selected }">
            <Handle type="target" :position="Position.Left" />
            <span class="block-kind">
              <component :is="icons[data.kind]" />
              {{ t(data.kind) }}
            </span>
            <input
              :value="data.label"
              class="nodrag nowheel"
              :aria-label="t('blockName')"
              @input="rename(id, ($event.target as HTMLInputElement).value)"
              @keydown.stop
            />
            <Handle type="source" :position="Position.Right" />
          </div>
        </template>
      </VueFlow>
      <p v-if="!nodes.length" class="canvas-hint">{{ t('canvasHint') }}</p>
    </div>
  </div>
</template>
