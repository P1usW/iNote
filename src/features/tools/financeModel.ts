import { parseDate } from '@internationalized/date'
import type { Transaction } from './lifeModel'

export type Account = {
  id: string
  name: string
  type: string
  opening: number
  color: string
  archived: boolean
}
export type Budget = { id: string; category: string; month: string; limit: number }
export type Scheduled = Transaction & { interval: string; anchor?: string }
export function nextPayment(row: Scheduled) {
  const date = parseDate(row.date)
  const anchor = parseDate(row.anchor ?? row.date)
  const next = date.add({ [row.interval + 's']: 1 })

  return {
    ...row,
    anchor: anchor.toString(),
    date: (row.interval === 'month'
      ? next.set({ day: anchor.day })
      : row.interval === 'year'
        ? next.set({ month: anchor.month, day: anchor.day })
        : next
    ).toString(),
  }
}

export function bankDate(raw: string, format: string) {
  const parts = raw.trim().split(/[./-]/)
  const order = format.split('-')

  if (parts.length !== 3 || !parts.every((p) => /^\d+$/.test(p))) {
    return ''
  }

  const iso = ['YYYY', 'MM', 'DD']
    .map((k) => parts[order.indexOf(k)]?.padStart(2, '0'))
    .join('-')

  try {
    return parseDate(iso).toString() === iso ? iso : ''
  } catch {
    return ''
  }
}

export function bankAmount(raw: string, decimal: string) {
  const s = raw.trim().replace(/\s/g, '')
  const sep = decimal === ',' ? '\\.' : ','
  const test = new RegExp(
    '^[+-]?(?:\\d+|\\d{1,3}(?:' + sep + '\\d{3})+)(?:\\' + decimal + '\\d{1,2})?$',
  )

  if (!test.test(s)) {
    return null
  }

  const [whole, part = ''] = s.replaceAll(decimal === ',' ? '.' : ',', '').split(decimal)
  const n = Number(whole + part.padEnd(2, '0'))

  return Number.isSafeInteger(n) ? n : null
}

export function paymentKey(tx: Transaction) {
  return JSON.stringify([
    tx.account ?? 'main',
    tx.date,
    tx.cents,
    (tx.notes ?? '').trim().toLowerCase().replace(/\s+/g, ' '),
  ])
}
