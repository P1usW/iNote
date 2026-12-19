import {
  diagramElements,
  fitGroups,
  makeEdge,
  makeNode,
  palette,
  textAlignments,
  textFonts,
  textSizes,
  type Block,
  type FlowNode,
  type FlowEdge,
  type TextStyle,
  type Wire,
} from './diagramModel'

type Fragment = { nodes: Block[]; edges: Wire[] }
const prefix = 'iNote/diagram-selection/1\n'
const kinds = new Set<string>([
  ...Object.values(palette).flat(),
  'text',
  'group',
  'imageNode',
])
let localCopy = ''
let localOnly = false
let pendingWrite = Promise.resolve()

export function copySelection(nodes: FlowNode[], edges: FlowEdge[]) {
  const ids = new Set(nodes.filter((n) => n.selected).map((n) => n.id))
  const edgesOnly = !ids.size

  if (edgesOnly) {
    for (const edge of edges.filter((e) => e.selected)) {
      ids.add(edge.source)
      ids.add(edge.target)
    }
  }

  if (!ids.size) {
    return
  }

  for (const node of nodes) {
    if (node.data.groupId && ids.has(node.data.groupId)) {
      ids.add(node.id)
    }
  }

  const fragment = diagramElements(
    nodes.filter((n) => ids.has(n.id)),
    edges.filter(
      (e) => ids.has(e.source) && ids.has(e.target) && (!edgesOnly || e.selected),
    ),
  )

  for (const node of fragment.nodes) {
    if (node.groupId && !ids.has(node.groupId)) {
      delete node.groupId
    }
  }

  const text = prefix + JSON.stringify(fragment)

  localCopy = text
  pendingWrite = pendingWrite.then(async () => {
    try {
      await navigator.clipboard.writeText(text)
      localOnly = false
    } catch {
      // WebViews with clipboard access disabled can still copy between open diagrams.
      localOnly = true
    }
  })

  return { ids, written: pendingWrite }
}

function isTextStyle(style: TextStyle) {
  return (
    style &&
    typeof style.font === 'string' &&
    Object.hasOwn(textFonts, style.font) &&
    typeof style.size === 'string' &&
    Object.hasOwn(textSizes, style.size) &&
    textAlignments.includes(style.align) &&
    (style.color === undefined ||
      (typeof style.color === 'string' && /^#[a-f0-9]{6}$/i.test(style.color)))
  )
}

function isBlock(value: Block) {
  return (
    value &&
    typeof value.id === 'string' &&
    value.id.length > 0 &&
    kinds.has(value.kind) &&
    (value.link === undefined || typeof value.link === 'string') &&
    (value.kind !== 'imageNode' ||
      (typeof value.src === 'string' &&
        /^data:image\/(png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(value.src) &&
        typeof value.width === 'number' &&
        value.width >= 32 &&
        value.width <= 2000)) &&
    (value.textStyle === undefined ||
      (value.kind === 'text' && isTextStyle(value.textStyle))) &&
    typeof value.label === 'string' &&
    Number.isFinite(value.x) &&
    Number.isFinite(value.y)
  )
}

// Clipboard contents may have been edited outside iNote. Validate the fragment before inserting anything.
function decode(text: string): Fragment | undefined {
  if (!text.startsWith(prefix)) {
    return
  }

  try {
    const fragment: Fragment = JSON.parse(text.slice(prefix.length))
    const { nodes, edges } = fragment

    if (
      !Array.isArray(nodes) ||
      !nodes.length ||
      !nodes.every(isBlock) ||
      !Array.isArray(edges)
    ) {
      return
    }

    const byId = new Map(nodes.map((n) => [n.id, n.kind]))
    const validGroups = nodes.every(
      (n) =>
        n.groupId === undefined ||
        (n.kind !== 'group' && byId.get(n.groupId) === 'group'),
    )
    const endpoints = new Set(
      nodes.filter((n) => n.kind !== 'group' && n.kind !== 'text').map((n) => n.id),
    )
    const validEdges = edges.every(
      (e) =>
        e &&
        endpoints.has(e.source) &&
        endpoints.has(e.target) &&
        typeof e.label === 'string' &&
        typeof e.dashed === 'boolean' &&
        typeof e.bidirectional === 'boolean',
    )

    if (byId.size === nodes.length && validGroups && validEdges) {
      return fragment
    }
  } catch {
    // Ignore non-diagram or incomplete clipboard data.
  }
}

export async function readSelection() {
  await pendingWrite

  if (localOnly) {
    return decode(localCopy)
  }

  try {
    return decode(await navigator.clipboard.readText())
  } catch {
    return decode(localCopy)
  }
}

export function duplicateFragment(fragment: Fragment, dx: number, dy: number) {
  const ids = new Map(fragment.nodes.map((n) => [n.id, crypto.randomUUID()]))
  const nodes = fragment.nodes.map((node) => ({
    ...makeNode({
      ...node,
      id: ids.get(node.id)!,
      groupId: node.groupId ? ids.get(node.groupId) : undefined,
      x: node.x + dx,
      y: node.y + dy,
    }),
    selected: true,
  }))
  const edges = fragment.edges.map((edge) =>
    makeEdge({
      ...edge,
      id: crypto.randomUUID(),
      source: ids.get(edge.source)!,
      target: ids.get(edge.target)!,
    }),
  )

  return { nodes: fitGroups(nodes), edges }
}
