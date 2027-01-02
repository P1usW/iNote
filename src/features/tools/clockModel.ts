export function counter() {
  return { started: null as number | null, elapsed: 0 }
}

export function elapsed(c: ReturnType<typeof counter>, now: number) {
  return c.elapsed + (c.started === null ? 0 : Math.max(0, now - c.started))
}

export function displayTime(ms: number, fine = false) {
  const n = Math.max(0, fine ? Math.floor(ms / 1000) : Math.ceil(ms / 1000))
  const pad = (i: number) => String(i).padStart(2, '0')

  return (
    [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60].map(pad).join(':') +
    (fine ? '.' + pad(Math.floor(ms / 10) % 100) : '')
  )
}

type Counter = ReturnType<typeof counter>
type ClockMode = 'countdown' | 'watch'
export type DesktopRow = Counter & {
  mode: import('./widgets').Mode
  style?: import('./widgets').Style
  lines?: string[]
  pending?: boolean
  project?: string
  task?: string
  duration: number
  done: boolean
}
export type ClockSnapshot = {
  profile: string
  revision: number
  rows: DesktopRow[]
  appearance: { theme: 'light' | 'dark'; language: 'ru' | 'en'; uiAnimations: boolean }
}
export type ClockAction = {
  revision: number
  mode: DesktopRow['mode']
  project?: string
  task?: string
  action:
    | 'task'
    | 'open'
    | 'inbox'
    | 'hide'
    | 'pause'
    | 'resume'
    | 'repeat'
    | 'reset'
    | 'expire'
    | 'stop'
}

export function desktopRows(
  clocks: Record<ClockMode, Counter>,
  prefs: { desktopTimer?: boolean; desktopWatch?: boolean },
  duration: number,
  done: boolean,
) {
  const rows: DesktopRow[] = []

  for (const mode of ['countdown', 'watch'] as const) {
    const timer = mode === 'countdown'
    const enabled = timer ? prefs.desktopTimer : prefs.desktopWatch
    const clock = clocks[mode]

    if (
      enabled !== false &&
      (clock.started !== null || clock.elapsed > 0 || (timer && done))
    ) {
      rows.push({ mode, ...clock, duration: timer ? duration : 0, done: timer && done })
    }
  }

  return rows
}

export function rowTime(row: DesktopRow, now: number) {
  const ms = elapsed(row, now)

  return row.mode === 'countdown' ? Math.max(0, row.duration - ms) : ms
}

export function acceptsAction(snapshot: ClockSnapshot | null, command: ClockAction) {
  if (!snapshot || snapshot.revision !== command.revision) {
    return false
  }

  const row = snapshot.rows.find((item) => item.mode === command.mode)

  if (!row) {
    return false
  }

  if (['worldClock', 'calendar', 'quick'].includes(row.mode)) {
    return (
      command.action === 'open' ||
      command.action === 'hide' ||
      (row.mode === 'quick' && command.action === 'inbox')
    )
  }

  switch (command.action) {
    case 'open':
    case 'hide':
      return true
    case 'task':
      return row.mode === 'tracking' && !!row.task
    case 'stop':
      return row.mode === 'recorder' || row.mode === 'tracking'
    case 'reset':
      return row.mode !== 'recorder' && row.mode !== 'tracking'
    case 'pause':
      return row.started !== null
    case 'resume':
      return row.started === null && !row.done
    case 'expire':
      return row.mode === 'countdown' && row.started !== null
    case 'repeat':
      return row.done
    default:
      return false
  }
}
