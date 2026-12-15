import assert from 'node:assert/strict'
import { test } from 'node:test'
import { parseDate } from '@internationalized/date'
import {
  eventRange,
  eventsByDay,
  lastDay,
  newEvent,
  period,
  positionEvents,
  textColor,
} from '../src/features/tools/calendar/calendarModel.ts'

test('month and week start on Monday and include adjacent dates across years', () => {
  const leap = period(parseDate('2024-02-29'), 'month')

  assert.equal(leap.start, '2024-01-29T00:00')
  assert.equal(leap.end, '2024-03-04T00:00')
  assert.equal(leap.dates.length, 35)
  assert.equal(period(parseDate('2026-03-01'), 'month').dates.length, 42)

  const week = period(parseDate('2025-01-01'), 'week')

  assert.equal(week.start, '2024-12-30T00:00')
  assert.equal(week.end, '2025-01-06T00:00')
})

test('exclusive end handles midnight and inclusive all-day form dates', () => {
  const date = '2024-02-29'
  const night = newEvent(date, 23)
  const days = [parseDate(date), parseDate('2024-03-01'), parseDate('2024-03-02')]
  const range = eventRange(date, '', '2024-03-01', '', true)

  assert.equal(night.end, '2024-03-01T00:00')
  assert.equal(range.end, '2024-03-02T00:00')
  assert.equal(lastDay(range.end), '2024-03-01')
  assert.equal(eventRange(date, '10:00', date, '10:00', false), null)
  assert.equal(eventRange(date, '10:00', date, '09:59', false), null)
  assert.equal(eventRange(date, '', '2024-02-28', '', true), null)

  const allDay = { ...range, allDay: true, id: 'a' }
  const late = { ...night, id: 'b' }
  const early = { ...newEvent(date, 8), id: 'c' }
  const shorter = { ...early, end: date + 'T08:30', id: 'd' }

  assert.deepEqual(eventsByDay(days, [late, early, shorter, allDay]), [
    [allDay, shorter, early, late],
    [allDay],
    [],
  ])
})

test('week clips overnight events and allocates lanes separately for each overlap group', () => {
  const date = '2026-12-15'
  const events = [
    { start: '2026-12-14T23:00', end: date + 'T09:30' },
    { start: date + 'T09:00', end: date + 'T11:00' },
    { start: date + 'T10:00', end: date + 'T11:00' },
    { start: date + 'T11:00', end: '2026-12-16T01:00' },
  ]
  const slots = positionEvents({ date, events })

  assert.deepEqual(
    slots.map(({ column, columns }) => [column, columns]),
    [
      [0, 2],
      [1, 2],
      [0, 2],
      [0, 1],
    ],
  )
  assert.equal(slots[0].start, 0)
  assert.equal(slots[3].end, 1440)
  assert.equal(positionEvents({ date, events: [newEvent(date, 0, true)] }).length, 0)
})

test('card text adapts to custom colors', () => {
  assert.equal(textColor('#032041'), '#ffffff')
  assert.equal(textColor('#ffdb00'), '#000000')
})
