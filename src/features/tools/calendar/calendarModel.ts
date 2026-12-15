import {
  type CalendarDate,
  endOfMonth,
  endOfWeek,
  parseDate,
  startOfMonth,
  startOfWeek,
} from '@internationalized/date'
import type { CalendarEvent, EventInput } from '@/api'

export type CalendarView = 'month' | 'week'
export interface CalendarDay {
  date: string
  label: string
  weekday: string
  number: number
  isToday: boolean
  inMonth: boolean
  events: CalendarEvent[]
}

export const palette = [
  '#bfd8ff',
  '#b6e4d3',
  '#d2e8ad',
  '#f9de96',
  '#ffbc98',
  '#ffb9c9',
  '#dcc8ff',
  '#c3cddc',
]

export function period(anchor: CalendarDate, view: CalendarView) {
  const first = startOfWeek(view === 'month' ? startOfMonth(anchor) : anchor, 'en', 'mon')
  const last = endOfWeek(view === 'month' ? endOfMonth(anchor) : anchor, 'en', 'mon')
  const dates = Array.from({ length: last.compare(first) + 1 }, (_, days) =>
    first.add({ days }),
  )

  return { dates, start: midnight(first), end: midnight(last.add({ days: 1 })) }
}

function midnight(date: CalendarDate) {
  return date.toString() + 'T00:00'
}

export function eventsByDay(days: CalendarDate[], events: CalendarEvent[]) {
  const sorted = [...events].sort(
    (a, b) =>
      Number(b.allDay) - Number(a.allDay) ||
      a.start.localeCompare(b.start) ||
      a.end.localeCompare(b.end) ||
      a.id.localeCompare(b.id),
  )

  return days.map((date) => {
    const start = midnight(date)
    const end = midnight(date.add({ days: 1 }))

    return sorted.filter((event) => event.start < end && event.end > start)
  })
}

export function newEvent(date: string, hour = 9, allDay = false): EventInput {
  const next = parseDate(date).add({ days: 1 })

  return {
    title: '',
    description: '',
    color: palette[0],
    allDay,
    start: date + 'T' + timeLabel(allDay ? 0 : hour),
    end: allDay || hour === 23 ? midnight(next) : date + 'T' + timeLabel(hour + 1),
  }
}

export function timeLabel(hour: number) {
  return String(hour).padStart(2, '0') + ':00'
}

export function lastDay(end: string) {
  return parseDate(end.slice(0, 10)).subtract({ days: 1 }).toString()
}

export function eventRange(
  startDate: string,
  startTime: string,
  endDate: string,
  endTime: string,
  allDay: boolean,
) {
  if (!startDate || !endDate || (!allDay && (!startTime || !endTime))) {
    return null
  }

  try {
    const start = startDate + 'T' + (allDay ? '00:00' : startTime)
    const end = allDay
      ? midnight(parseDate(endDate).add({ days: 1 }))
      : endDate + 'T' + endTime

    return start.length === 16 && end.length === 16 && start < end ? { start, end } : null
  } catch {
    return null
  }
}

export function textColor(background: string) {
  const [red, green, blue] = [1, 3, 5].map((index) => {
    const channel = parseInt(background.slice(index, index + 2), 16) / 255

    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
  })
  const luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue

  return luminance > 0.179 ? '#000000' : '#ffffff'
}

function minutes(dateTime: string) {
  return Number(dateTime.slice(11, 13)) * 60 + Number(dateTime.slice(14))
}

interface Placement {
  event: CalendarEvent
  start: number
  end: number
  column: number
  columns: number
}

// Each connected group of overlapping events shares its own column count.
// Reserve a small hit target for very short events, including at the end of the day.
export function positionEvents(day: CalendarDay) {
  const result: Placement[] = []
  const ends: number[] = []
  let groupStart = 0
  let groupEnd = 0

  function finishGroup() {
    for (let i = groupStart; i < result.length; i++) {
      result[i].columns = ends.length
    }

    groupStart = result.length
    ends.length = 0
  }

  for (const event of day.events) {
    if (event.allDay) {
      continue
    }

    const start = event.start.startsWith(day.date)
      ? Math.min(minutes(event.start), 1420)
      : 0
    const end = event.end.startsWith(day.date)
      ? Math.max(minutes(event.end), start + 20)
      : 1440

    if (start >= groupEnd) {
      finishGroup()
    }

    const free = ends.findIndex((value) => value <= start)
    const column = free < 0 ? ends.length : free

    ends[column] = end
    groupEnd = Math.max(groupEnd, end)
    result.push({ event, start, end, column, columns: 1 })
  }

  finishGroup()

  return result
}
