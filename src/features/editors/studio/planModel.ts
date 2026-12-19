export type Task = {
  number: number
  title: string
  start?: string
  due?: string
  parent?: number
  milestone?: boolean
  progress?: number
  done?: boolean
}
export type Link = { source: number; target: number; kind: 'blocks' | 'related' }
export const iso = (n: number) => new Date(n * 86400000).toISOString().slice(0, 10)
export const day = (date: string) =>
  Math.floor(Date.parse(date + 'T00:00:00Z') / 86400000)
export const currentDay = () => {
  const d = new Date()

  return iso(Math.floor(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86400000))
}

export function canParent(tasks: Task[], n: number, parent: number) {
  const seen = new Set([n])

  while (parent) {
    if (seen.has(parent)) {
      return false
    }

    seen.add(parent)
    parent = tasks.find((t) => t.number === parent)?.parent ?? 0
  }

  return true
}

export function canBlock(links: Link[], a: number, b: number) {
  const queue = [b]
  const visited = new Set<number>()

  while (queue.length) {
    const next = queue.pop()!

    if (next === a) {
      return false
    }

    if (visited.has(next)) {
      continue
    }

    visited.add(next)

    for (const edge of links) {
      if (edge.kind === 'blocks' && edge.source === next) {
        queue.push(edge.target)
      }
    }
  }

  return true
}

export function setDate(t: Task, key: 'start' | 'due', date: string) {
  t[key] = date

  if (t.milestone || (date && t.start && t.due && t.start > t.due)) {
    t[key === 'start' ? 'due' : 'start'] = date
  }
}

export function moveTask(t: Task, to: string) {
  const length = t.start && t.due ? day(t.due) - day(t.start) : 0

  t.start = to
  t.due = iso(day(to) + length)
}

export function percent(t: Task, value: number) {
  t.progress = value
  t.done = value === 100
}

export function overdue(t: Task) {
  return !!(t.due && !t.done && t.due < currentDay())
}
