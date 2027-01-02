import type { CalendarEvent } from '@/api'
import {
  parseDate,
  getLocalTimeZone,
  today,
  type CalendarDate,
} from '@internationalized/date'

export const localDate = () => today(getLocalTimeZone()).toString()
export function newContact() {
  return {
    id: crypto.randomUUID() as string,
    name: '',
    surname: '',
    phone: '',
    email: '',
    company: '',
    job: '',
    birthday: '',
    address: '',
    notes: '',
  }
}

export type Contact = ReturnType<typeof newContact>
export const fullName = (contact: Contact) =>
  [contact.name, contact.surname].join(' ').trim()
export function birthdays(
  contacts: Contact[],
  dates: CalendarDate[],
  label: string,
): CalendarEvent[] {
  const events: CalendarEvent[] = []

  for (const contact of contacts) {
    if (!contact.birthday) {
      continue
    }

    const birth = parseDate(contact.birthday)

    for (const date of dates) {
      if (date.year >= birth.year && birth.set({ year: date.year }).compare(date) === 0) {
        events.push({
          id: 'birthday-' + contact.id,
          title: label + ' · ' + fullName(contact),
          description: '',
          start: date.toString() + 'T00:00',
          end: date.add({ days: 1 }).toString() + 'T00:00',
          allDay: true,
          color: '#f9de96',
        })
      }
    }
  }

  return events
}

export function cents(value: string) {
  const match = /^([+-]?)(\d+)(?:[.,](\d{1,2}))?$/.exec(value.trim())

  if (!match) {
    return null
  }

  const n = Number(match[2] + (match[3] || '').padEnd(2, '0'))

  return Number.isSafeInteger(n) ? n * (match[1] === '-' ? -1 : 1) : null
}

export type Transaction = {
  id: string
  date: string
  category: string
  account?: string
  to?: string
  cents: number
  notes: string
}
export function totals(
  rows: Transaction[],
  month: string,
  opening: number,
  account = '',
) {
  let income = 0
  let expense = 0
  let balance = opening
  const groups = new Map<string, number>()

  for (const tx of rows) {
    const source = tx.account ?? 'main'

    if (tx.to) {
      if (account === source) {
        balance += tx.cents
      }

      if (account === tx.to) {
        balance -= tx.cents
      }

      continue
    }

    if (account && source !== account) {
      continue
    }

    balance += tx.cents

    if (!tx.date.startsWith(month)) {
      continue
    }

    if (tx.cents > 0) {
      income += tx.cents
    } else {
      expense -= tx.cents
      groups.set(tx.category, (groups.get(tx.category) || 0) - tx.cents)
    }
  }

  return { balance, income, expense, groups }
}

export function review<T>(queue: T[], again: boolean) {
  const [first, ...rest] = queue

  return again && queue.length ? [...rest, first] : rest
}
