export interface Block {
  id: string
  x: number
  y: number
  width: number
  height: number
  visible: boolean
  name?: string
  filter?: 'soon' | 'late' | 'week' | 'all'
  hideDone?: boolean
}
export function collide(a: Block, b: Block) {
  return (
    a.x < b.x + b.width &&
    a.x + a.width > b.x &&
    a.y < b.y + b.height &&
    a.y + a.height > b.y
  )
}

export function arrange(items: Block[], columns = 12, priority = '') {
  const placed: Block[] = []

  for (const item of [...items].sort(
    (a, b) => Number(b.id === priority) - Number(a.id === priority),
  )) {
    const width = Math.min(columns, Math.max(1, item.width))
    const block = {
      ...item,
      width,
      x: Math.min(columns - width, Math.max(0, item.x)),
      y: Math.max(0, item.y),
    }

    if (block.visible) {
      let conflict = placed.find((b) => b.visible && collide(block, b))

      while (conflict) {
        block.y = conflict.y + conflict.height
        conflict = placed.find((b) => b.visible && collide(block, b))
      }
    }

    placed.push(block)
  }

  return items.map((item) => placed.find((p) => p.id === item.id)!)
}

export function makeBlocks(
  prefs: {
    order: readonly string[]
    enabled: readonly string[]
    blocks?: Block[]
    allBoards?: boolean
  },
  boards: string[],
  cities: boolean,
) {
  const list = JSON.parse(JSON.stringify(prefs.blocks ?? [])) as Block[]
  const known = new Set(list.map((b) => b.id))
  let n = 0
  const bottom = list.reduce((y, b) => Math.max(y, b.visible ? b.y + b.height : 0), 0)

  for (const id of [
    ...prefs.order,
    'worldClock',
    'week',
    ...boards.map((uid) => 'board:' + uid),
  ]) {
    if (known.has(id)) {
      continue
    }

    const visible =
      prefs.enabled.includes(id) ||
      (id === 'worldClock' && cities) ||
      (id.startsWith('board:') && !!prefs.allBoards)

    list.push({
      id,
      x: id === 'week' ? 0 : (n % 3) * 4,
      y: bottom + Math.floor(n / 3) * 3,
      width: id === 'week' ? 12 : 4,
      height: 3,
      visible,
      filter: 'soon',
      hideDone: true,
    })

    if (visible) {
      n++
    }
  }

  return arrange(list)
}
