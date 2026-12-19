import { computed, reactive } from 'vue'
import { canBlock, type Task, overdue } from '../studio/planModel'

export const taskTypes = ['task', 'bug', 'feature', 'improvement', 'story'] as const
export const priorities = ['low', 'normal', 'high', 'critical'] as const
export type TaskType = (typeof taskTypes)[number]
export type Priority = (typeof priorities)[number]
export type Relation = 'related' | 'blocks'
export type TextField = 'title' | 'description'
export type EntryKind =
  | TextField
  | 'created'
  | 'type'
  | 'priority'
  | 'column'
  | 'backlog'
  | 'linked'
  | 'unlinked'
  | 'comment'

export interface Activity {
  kind: EntryKind
  author: string
  at: number
  value: string
}
export interface Card extends Task {
  tags: string[]
  number: number
  title: string
  description: string
  kind: TaskType
  priority: Priority
  activity: Activity[]
}
export interface Column {
  id: string
  name: string
  cards: Card[]
}
export type NewCard = Pick<Card, 'title' | 'description' | 'kind' | 'priority'>
export interface Link {
  kind: Relation
  source: number
  target: number
}
interface Board {
  version: 3
  tags: { id: string; name: string; color: string }[]
  backlog: Card[]
  nextNumber: number
  columns: Column[]
  links: Link[]
}

export function useBoard(initial: string, author: string) {
  const parsed: Board = JSON.parse(initial)
  const board = reactive<Board>({
    ...parsed,
    version: 3,
    tags: parsed.tags ?? [],
    backlog: parsed.backlog ?? [],
  })

  for (const card of [...board.backlog, ...board.columns.flatMap((c) => c.cards)]) {
    card.tags ??= []
    card.parent ??= 0
  }

  const filters = reactive({
    search: '',
    kind: '',
    priority: '',
    tag: '',
    from: '',
    to: '',
    late: false,
    sort: '',
  })

  function visible(cards: Card[]) {
    const f = filters
    const list = cards.filter(
      (c) =>
        (!f.search || c.title.toLowerCase().includes(f.search.toLowerCase())) &&
        (!f.kind || c.kind === f.kind) &&
        (!f.priority || c.priority === f.priority) &&
        (!f.tag || c.tags.includes(f.tag)) &&
        (!f.late || overdue(c)) &&
        (!f.from || (c.due ?? '') >= f.from) &&
        (!f.to || (!!c.due && c.due <= f.to)),
    )

    if (f.sort === 'priority') {
      list.sort((a, b) => priorities.indexOf(b.priority) - priorities.indexOf(a.priority))
    }

    if (f.sort === 'due') {
      list.sort((a, b) => (a.due || 'z').localeCompare(b.due || 'z'))
    }

    return list
  }

  const byNumber = computed(() => {
    const index = new Map<number, { card: Card; column: Column | null }>()

    for (const card of board.backlog) {
      index.set(card.number, { card, column: null })
    }

    for (const column of board.columns) {
      for (const card of column.cards) {
        index.set(card.number, { card, column })
      }
    }

    return index
  })

  function record(card: Card, kind: EntryKind, value = '') {
    card.activity.push({ kind, value, author, at: Date.now() })
  }

  function addColumn(name: string) {
    board.columns.push({ id: crypto.randomUUID(), name, cards: [] })
  }

  function reorderColumn(id: string, to: number) {
    const from = board.columns.findIndex((column) => column.id === id)

    if (from >= 0 && to >= 0 && to < board.columns.length && from !== to) {
      const [column] = board.columns.splice(from, 1)

      board.columns.splice(to, 0, column)
    }
  }

  function removeColumn(column: Column) {
    const index = board.columns.indexOf(column)

    if (index < 0) {
      return
    }

    for (const card of column.cards) {
      record(card, 'backlog', column.name)
      board.backlog.push(card)
    }

    board.columns.splice(index, 1)
  }

  function addCard(column: Column | null, fields: NewCard) {
    const card: Card = {
      number: board.nextNumber++,
      tags: [],
      parent: 0,
      ...fields,
      activity: [],
    }

    record(card, 'created')
    const cards = column?.cards ?? board.backlog

    cards.push(card)
  }

  function setText(card: Card, field: TextField, value: string, continuing: boolean) {
    if (card[field] === value || (field === 'title' && !value.trim())) {
      return
    }

    card[field] = value
    const summary = field === 'title' ? value : ''
    const last = card.activity.at(-1)

    if (continuing && last?.kind === field) {
      last.value = summary
    } else {
      record(card, field, summary)
    }
  }

  function setType(card: Card, kind: TaskType) {
    if (card.kind !== kind) {
      card.kind = kind
      record(card, 'type', kind)
    }
  }

  function setPriority(card: Card, priority: Priority) {
    if (card.priority !== priority) {
      card.priority = priority
      record(card, 'priority', priority)
    }
  }

  function move(
    number: number,
    destination: Column | null,
    before: number | null = null,
  ) {
    const current = byNumber.value.get(number)

    if (!current || number === before) {
      return
    }

    const { card, column } = current

    const sourceCards = column?.cards ?? board.backlog
    const destinationCards = destination?.cards ?? board.backlog

    sourceCards.splice(sourceCards.indexOf(card), 1)
    const position = destinationCards.findIndex((item) => item.number === before)

    destinationCards.splice(position < 0 ? destinationCards.length : position, 0, card)

    if (destination?.id !== column?.id) {
      if (destination) {
        record(card, 'column', destination.name)
      } else if (column) {
        record(card, 'backlog', column.name)
      }
    }
  }

  function connect(card: Card, other: Card, kind: Relation) {
    if (
      card.number === other.number ||
      (kind === 'blocks' && !canBlock(board.links, card.number, other.number)) ||
      board.links.some(
        (link) =>
          (link.source === card.number && link.target === other.number) ||
          (link.source === other.number && link.target === card.number),
      )
    ) {
      return
    }

    board.links.push({ kind, source: card.number, target: other.number })
    record(card, 'linked', String(other.number))
    record(other, 'linked', String(card.number))
  }

  function disconnect(link: Link) {
    const index = board.links.indexOf(link)

    if (index >= 0) {
      board.links.splice(index, 1)
      record(byNumber.value.get(link.source)!.card, 'unlinked', String(link.target))
      record(byNumber.value.get(link.target)!.card, 'unlinked', String(link.source))
    }
  }

  return {
    board,
    byNumber,
    filters,
    visible,
    record,
    addColumn,
    reorderColumn,
    removeColumn,
    addCard,
    setText,
    setType,
    setPriority,
    move,
    connect,
    disconnect,
  }
}

export type BoardModel = ReturnType<typeof useBoard>
