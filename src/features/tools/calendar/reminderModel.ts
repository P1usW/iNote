import type { CalendarEvent, Reminder } from '@/api'

export function reminderTime(start: string, allDay: boolean, rule: Reminder) {
  if (rule.until !== undefined) {
    return rule.until
  }

  if (rule.at !== undefined) {
    return Date.parse(rule.at)
  }

  const time = allDay && rule.time ? start.slice(0, 10) + 'T' + rule.time : start

  return Date.parse(time) - rule.minutes * 60000
}

export function dueReminders(events: CalendarEvent[], now: number) {
  return events
    .flatMap((event) =>
      (event.reminders ?? []).flatMap((rule) => {
        const time = reminderTime(event.start, event.allDay, rule)

        return !rule.done && time <= now
          ? [{ event, rule, time, key: [event.id, rule.id, time].join('/') }]
          : []
      }),
    )
    .sort((a, b) => a.time - b.time)
}
