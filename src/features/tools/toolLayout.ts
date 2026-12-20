import type { Snapshot, ToolId } from '@/api'
import type { categories } from './registry'

export type Category = (typeof categories)[number]
export type Group = Category | 'favorites'
export type Placement = { group: Group; index: number }
type Layout = Pick<Snapshot, 'toolOrder' | 'favoriteTools'>
type Tool = { id: ToolId; category: Category }

// The full order keeps a slot for each favorite in its original category.
export function groupIds(layout: Layout, tools: readonly Tool[], group: Group): ToolId[] {
  const ids = new Set(
    tools.filter((t) => group === 'favorites' || t.category === group).map((t) => t.id),
  )

  if (group === 'favorites') {
    return layout.favoriteTools.filter((id) => ids.has(id))
  }

  const order = [...new Set([...layout.toolOrder, ...ids])]

  return order.filter((id) => ids.has(id) && !layout.favoriteTools.includes(id))
}

export function insertAt(ids: ToolId[], id: ToolId, index: number) {
  const next = ids.filter((item) => item !== id)

  next.splice(Math.max(0, index), 0, id)

  return next
}

export function moveTool(
  layout: Layout,
  tools: readonly Tool[],
  tool: Tool,
  target?: Placement,
): Layout {
  const { id, category } = tool

  if (target && target.group !== category && target.group !== 'favorites') {
    return layout
  }

  const leaving = layout.favoriteTools.includes(id)
  const pin = target ? target.group === 'favorites' : !leaving
  const favoriteTools = pin
    ? insertAt(layout.favoriteTools, id, target?.index ?? layout.favoriteTools.length)
    : layout.favoriteTools.filter((item) => item !== id)
  let toolOrder = [...new Set([...layout.toolOrder, ...tools.map((t) => t.id)])]

  if (target && !pin) {
    const visible = groupIds({ toolOrder, favoriteTools }, tools, category)
    const sorted = insertAt(visible, id, target.index)
    // Only replace the visible slots. Other favorites will return to their saved places.
    let index = 0

    toolOrder = toolOrder.map((item) => (visible.includes(item) ? sorted[index++] : item))
  }

  if (
    toolOrder.join() === layout.toolOrder.join() &&
    favoriteTools.join() === layout.favoriteTools.join()
  ) {
    return layout
  }

  return { toolOrder, favoriteTools }
}
