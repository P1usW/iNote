export type Tab = { uid: string; pinned: boolean; query: Record<string, string> }
export type Pane = { tabs: Tab[]; selected: string }
export type Layout = {
  panes: Pane[]
  focus: number
  ratio: number
  stacked: boolean
  placement?: unknown
}
export function emptyPane(): Pane {
  return { tabs: [], selected: '' }
}

export function emptyLayout(): Layout {
  return { panes: [emptyPane()], focus: 0, ratio: 0.5, stacked: false }
}

export function owner(layout: Layout, id: string) {
  return layout.panes.findIndex((p) => p.tabs.some((t) => t.uid === id))
}

export function tidy(layout: Layout) {
  const current = layout.panes[layout.focus]

  layout.panes = layout.panes.filter((p) => p.tabs.length)

  if (!layout.panes.length) {
    layout.panes = [emptyPane()]
  }

  layout.focus = Math.max(0, layout.panes.indexOf(current))

  for (const p of layout.panes) {
    if (!p.tabs.some((t) => t.uid === p.selected)) {
      p.selected = p.tabs[0]?.uid ?? ''
    }

    p.tabs.sort((a, b) => Number(b.pinned) - Number(a.pinned))
  }
}

export function removeTab(layout: Layout, id: string) {
  const p = layout.panes[owner(layout, id)]

  if (!p) {
    return
  }

  const index = p.tabs.findIndex((t) => t.uid === id)
  const [tab] = p.tabs.splice(index, 1)

  if (p.selected === id) {
    p.selected = (p.tabs[index] ?? p.tabs.at(-1))?.uid ?? ''
  }

  tidy(layout)

  return tab
}

export function placeTab(layout: Layout, tab: Tab, target: number, index?: number) {
  const source = layout.panes[owner(layout, tab.uid)]

  if (source) {
    source.tabs = source.tabs.filter((t) => t.uid !== tab.uid)
  }

  const pane = layout.panes[target] ?? (layout.panes[target] = emptyPane())

  pane.tabs.splice(index ?? pane.tabs.length, 0, tab)
  pane.selected = tab.uid
  layout.focus = target
  tidy(layout)
}
