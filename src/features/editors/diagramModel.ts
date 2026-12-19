import {
  MarkerType,
  type Edge,
  type Node,
  type NodeChangeset,
  type Viewport,
} from '@xyflow/vue'

export const palette = {
  participants: ['actor', 'client', 'service', 'externalService', 'worker', 'scheduler'],
  network: [
    'apiGateway',
    'loadBalancer',
    'cdn',
    'dns',
    'firewall',
    'switchNode',
    'routerNode',
    'wifi',
  ],
  geometry: ['rectangle', 'circle', 'triangle'],
  flowchart: ['decision', 'terminator', 'inputOutput'],
  infrastructure: [
    'cloudNode',
    'containerNode',
    'region',
    'proxy',
    'eventBus',
    'microservice',
  ],
  interfaces: ['desktop', 'mobile', 'browser'],
  data: ['database', 'queue', 'cache', 'objectStorage'],
  logic: ['condition'],
} as const

export type ComponentKind = (typeof palette)[keyof typeof palette][number]
export type Kind = ComponentKind | 'text' | 'group' | 'imageNode'
export const textFonts = {
  Inter: 'inherit',
  Arial: 'Arial, sans-serif',
  Verdana: 'Verdana, sans-serif',
  Georgia: 'Georgia, serif',
  'Times New Roman': '"Times New Roman", serif',
  'Courier New': '"Courier New", monospace',
}
export const textSizes = { S: 12, M: 14, L: 18, XL: 24 }
export const textAlignments = ['left', 'center', 'right'] as const
export type TextStyle = {
  font: keyof typeof textFonts
  size: keyof typeof textSizes
  align: (typeof textAlignments)[number]
  color?: string
}
export const defaultTextStyle: TextStyle = { font: 'Inter', size: 'M', align: 'left' }

type BlockData = {
  kind: Kind
  label: string
  groupId?: string
  textStyle?: TextStyle
  src?: string
  width?: number
  link?: string
}
export type Block = BlockData & { id: string; x: number; y: number }
export type FlowNode = Node<BlockData, 'block'>
export type WireStyle = { dashed: boolean; bidirectional: boolean }
export type Wire = {
  id: string
  source: string
  target: string
  label: string
} & WireStyle
export type FlowEdge = Edge<WireStyle> & { label: string; data: WireStyle }

interface Diagram {
  version: 2 | 3
  nodes: Block[]
  edges: Wire[]
  viewport: Viewport
}

interface LegacyDiagram {
  version: 1
  nodes: (Omit<Block, 'kind' | 'groupId' | 'textStyle'> & {
    kind: 'service' | 'database' | 'queue'
  })[]
  edges: Pick<Wire, 'id' | 'source' | 'target'>[]
  viewport: Viewport
}

export function makeNode({
  id,
  x,
  y,
  kind,
  label,
  groupId,
  textStyle,
  src,
  width,
  link,
}: Block): FlowNode {
  return {
    id,
    type: 'block',
    position: { x, y },
    data: { kind, label, groupId, textStyle, src, width, link },
    style: kind === 'group' ? { pointerEvents: 'none' } : undefined,
    zIndex: kind === 'group' ? -1 : 0,
    connectable: kind !== 'group' && kind !== 'text',
  }
}

const arrow = {
  type: MarkerType.ArrowClosed,
  orient: 'auto-start-reverse',
  width: 24,
  height: 24,
}

export function makeEdge({
  id,
  source,
  target,
  label,
  dashed,
  bidirectional,
}: Wire): FlowEdge {
  return {
    id,
    source,
    target,
    label,
    data: { dashed, bidirectional },
    markerEnd: arrow,
    markerStart: bidirectional ? arrow : undefined,
    class: dashed ? 'diagram-edge-dashed' : undefined,
  }
}

export function openDiagram(content: string) {
  const graph: Diagram | LegacyDiagram = JSON.parse(content)
  const edges =
    graph.version === 1
      ? graph.edges.map(({ id, source, target }) =>
          makeEdge({
            id,
            source,
            target,
            label: '',
            dashed: false,
            bidirectional: false,
          }),
        )
      : graph.edges.map(makeEdge)
  const nodes =
    graph.version === 1
      ? graph.nodes.map(({ id, kind, label, x, y }) =>
          makeNode({ id, kind, label, x, y }),
        )
      : fitGroups(graph.nodes.map(makeNode))

  return { nodes, edges, viewport: graph.viewport }
}

export function diagramElements(nodes: FlowNode[], edges: FlowEdge[]) {
  return {
    nodes: nodes.map(({ id, data, position }) => ({ id, ...data, ...position })),
    edges: edges.map(({ id, source, target, label, data }) => ({
      id,
      source,
      target,
      label,
      ...data,
    })),
  }
}

export function serializeDiagram(
  nodes: FlowNode[],
  edges: FlowEdge[],
  viewport: Viewport,
) {
  const graph: Diagram = { version: 3, ...diagramElements(nodes, edges), viewport }

  return JSON.stringify(graph)
}

// Frame geometry is derived from the members' absolute canvas positions.
export function fitGroups(nodes: FlowNode[]): FlowNode[] {
  const bounds = new Map<
    string,
    { left: number; top: number; right: number; bottom: number }
  >()

  for (const { data, position, measured } of nodes) {
    if (!data.groupId) {
      continue
    }

    const box = bounds.get(data.groupId)
    const right = position.x + (measured?.width ?? 178)
    const bottom = position.y + (measured?.height ?? 72)

    bounds.set(data.groupId, {
      left: Math.min(position.x, box?.left ?? position.x),
      top: Math.min(position.y, box?.top ?? position.y),
      right: Math.max(right, box?.right ?? right),
      bottom: Math.max(bottom, box?.bottom ?? bottom),
    })
  }

  return nodes.flatMap((node) => {
    if (node.data.kind !== 'group') {
      return [node]
    }

    const box = bounds.get(node.id)

    if (!box) {
      return []
    }

    const x = box.left - 18
    const y = box.top - 44
    const width = box.right - x + 18
    const height = box.bottom - y + 18

    if (
      node.position.x === x &&
      node.position.y === y &&
      node.width === width &&
      node.height === height
    ) {
      return [node]
    }

    return [{ ...node, position: { x, y }, width, height }]
  })
}

export function changeNodes(nodes: FlowNode[], changes: NodeChangeset<FlowNode>) {
  const frames = new Map(
    nodes.filter((n) => n.data.kind === 'group').map((n) => [n.id, n]),
  )

  if (!frames.size) {
    return changes.applyTo(nodes)
  }

  const moves = new Map<string, { x: number; y: number }>()
  const positions = changes.getByType('position')
  const moved = new Set(positions.filter((c) => c.position).map((c) => c.id))

  for (const { id, position } of positions) {
    const frame = frames.get(id)

    if (frame && position) {
      moves.set(id, {
        x: position.x - frame.position.x,
        y: position.y - frame.position.y,
      })
    }
  }

  for (const { id } of changes.getByType('remove')) {
    frames.delete(id)
  }

  const updated = changes.applyTo(nodes).map((node) => {
    const groupId = node.data.groupId

    if (groupId && !frames.has(groupId)) {
      return { ...node, data: { ...node.data, groupId: undefined } }
    }

    const delta = groupId && moves.get(groupId)

    if (delta && !moved.has(node.id)) {
      return {
        ...node,
        position: { x: node.position.x + delta.x, y: node.position.y + delta.y },
      }
    }

    return node
  })

  return fitGroups(updated)
}
