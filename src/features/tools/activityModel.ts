import type { Contact } from './lifeModel'

export type Project = { id: string; name: string; color: string; archived: boolean }
export type TaskRef = { uid: string; number: number }
export type Interval = {
  task?: TaskRef
  paused?: boolean
  session?: string
  id: string
  parent: string
  start: number
  end: number | null
  notes: string
}
export type Summary = {
  expense: number
  income: number
  currency: string
  diary: boolean
  latest: number
  best: number
  times: { id: string; ms: number }[]
  library: string[]
  decks: { id: string; name: string }[]
  contacts: Contact[]
}
export const pad = (n: number) => String(n).padStart(2, '0')
export function stamp(ms: number) {
  const d = new Date(ms)

  return (
    [d.getFullYear(), pad(d.getMonth() + 1), pad(d.getDate())].join('-') +
    'T' +
    [pad(d.getHours()), pad(d.getMinutes()), pad(d.getSeconds())].join(':')
  )
}

export function duration(ms: number) {
  const seconds = Math.floor(Math.max(0, ms) / 1000)

  return (
    pad(Math.floor(seconds / 3600)) +
    ':' +
    pad(Math.floor(seconds / 60) % 60) +
    ':' +
    pad(seconds % 60)
  )
}

export function overlap(entry: Interval, start: number, end: number, now: number) {
  return Math.max(0, Math.min(end, entry.end ?? now) - Math.max(start, entry.start))
}

export function rangeFor(mode: string, now: number, from: string, to: string) {
  const d = new Date(now)

  d.setHours(0, 0, 0, 0)

  if (mode === 'range') {
    return [Date.parse(from + 'T00:00'), Date.parse(to + 'T00:00')].map((n, i) => {
      const a = new Date(n)

      return a.setDate(a.getDate() + i)
    })
  }

  if (mode === 'week') {
    d.setDate(d.getDate() - ((d.getDay() + 6) % 7))
  }

  if (mode === 'month') {
    d.setDate(1)
  }

  const first = d.getTime()

  if (mode === 'month') {
    d.setMonth(d.getMonth() + 1)
  } else {
    d.setDate(d.getDate() + (mode === 'week' ? 7 : 1))
  }

  return [first, d.getTime()]
}

export function typingScore(
  correct: number,
  errors: number,
  attempts: number,
  seconds: number,
) {
  const speed = Math.round((correct * 60) / Math.max(1, seconds))

  return {
    speed,
    accuracy: attempts ? Math.round((100 * (attempts - errors)) / attempts) : 0,
  }
}

export const libraryUnits = {
  book: 'pages',
  film: 'minutes',
  series: 'episodes',
  game: 'percent',
} as const
export const statuses = ['planned', 'current', 'paused', 'finished', 'dropped'] as const
export function newWork() {
  return {
    id: crypto.randomUUID() as string,
    name: '',
    kind: 'book' as keyof typeof libraryUnits,
    status: 'planned' as (typeof statuses)[number],
    cover: '',
    creator: '',
    genre: '',
    year: '',
    details: '',
    review: '',
    rating: 0,
    from: '',
    to: '',
    progress: 0,
    total: 0,
    season: 1,
  }
}

export type Work = ReturnType<typeof newWork>
export function percent(item: Work) {
  const max = item.kind === 'game' ? 100 : item.total

  return item.status === 'finished'
    ? 100
    : max
      ? Math.min(100, Math.round((item.progress * 100) / max))
      : 0
}
