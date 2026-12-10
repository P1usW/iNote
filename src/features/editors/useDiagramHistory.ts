import { shallowRef, type ShallowRef } from 'vue'
import type { FlowNode, FlowEdge } from './diagramModel'

type Snapshot = { nodes: FlowNode[]; edges: FlowEdge[] }

export function useDiagramHistory(
  nodes: ShallowRef<FlowNode[]>,
  edges: ShallowRef<FlowEdge[]>,
) {
  // Flow changes replace objects, so consecutive snapshots share unchanged elements.
  const past = shallowRef<Snapshot[]>([])
  const future = shallowRef<Snapshot[]>([])
  let batch: string | undefined

  function record(key?: string) {
    if (key && batch === key) {
      return
    }

    batch = key
    past.value = [...past.value.slice(-99), { nodes: nodes.value, edges: edges.value }]
    future.value = []
  }

  function endBatch() {
    batch = undefined
  }

  function restore(from: typeof past, to: typeof past) {
    const snapshot = from.value.at(-1)

    if (!snapshot) {
      return
    }

    endBatch()
    to.value = [...to.value, { nodes: nodes.value, edges: edges.value }]
    from.value = from.value.slice(0, -1)
    nodes.value = snapshot.nodes
    edges.value = snapshot.edges
  }

  return {
    past,
    future,
    record,
    endBatch,
    undo: () => restore(past, future),
    redo: () => restore(future, past),
  }
}
