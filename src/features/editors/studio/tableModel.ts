export const kinds = [
  'text',
  'number',
  'money',
  'date',
  'check',
  'url',
  'choice',
  'multi',
  'formula',
] as const
export type Column = {
  id: string
  name: string
  kind: (typeof kinds)[number]
  formula: string
  options: string
  width: number
}
export type Row = { id: string; cells: Record<string, string> }
export type Table = { columns: Column[]; rows: Row[]; version: 1 }
export function letters(index: number): string {
  return (
    (index >= 26 ? letters(Math.floor(index / 26) - 1) : '') +
    String.fromCharCode(65 + (index % 26))
  )
}

export function clipboardRows(rows: string[][]) {
  return rows
    .map((row) =>
      row
        .map((field) =>
          /["\t\r\n]/.test(field) ? '"' + field.replaceAll('"', '""') + '"' : field,
        )
        .join('\t'),
    )
    .join('\n')
}

export function parseRows(text: string, sep?: string) {
  const source = text.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n')
  const first = source.split('\n')[0]

  sep ??= first.includes('\t')
    ? '\t'
    : first.includes(';') && !first.includes(',')
      ? ';'
      : ','
  const rows: string[][] = []
  let row: string[] = []
  let value = ''
  let quoted = false

  for (let i = 0; i < source.length; i++) {
    const c = source[i]

    if (c === '"' && (quoted || !value)) {
      if (quoted && source[i + 1] === '"') {
        value += '"'
        i++
      } else {
        quoted = !quoted
      }
    } else if (!quoted && (c === sep || c === '\n')) {
      row.push(value)
      value = ''

      if (c === '\n') {
        rows.push(row)
        row = []
      }
    } else {
      value += c
    }
  }

  if (quoted) {
    throw 'invalidDocument'
  }

  if (value || row.length || !source.endsWith('\n')) {
    rows.push([...row, value])
  }

  return rows
}

export function evaluate(expr: string, lookup: (name: string, op?: string) => number) {
  const tokens =
    expr
      .trim()
      .replace(/^=/, '')
      .match(/\d+(?:\.\d+)?|\[[^\]]+\]|[a-z]+|\S/gi) ?? []
  let i = 0

  function atom(): number {
    const token = tokens[i++]

    if (token === '-') {
      return -atom()
    }

    if (token === '(') {
      const n = sum()

      if (tokens[i++] !== ')') {
        throw Error()
      }

      return n
    }

    if (!token) {
      throw Error()
    }

    if (/^\d/.test(token)) {
      return Number(token)
    }

    if (tokens[i] === '(') {
      if (!/^(sum|avg|min|max|count)$/i.test(token)) {
        throw Error()
      }

      i++
      const col = tokens[i++]

      if (tokens[i++] !== ')') {
        throw Error()
      }

      return lookup(col, token.toUpperCase())
    }

    return lookup(token)
  }

  function product() {
    let n = atom()

    while (tokens[i] === '*' || tokens[i] === '/') {
      n = tokens[i++] === '*' ? n * atom() : n / atom()
    }

    return n
  }

  function sum() {
    let n = product()

    while (tokens[i] === '+' || tokens[i] === '-') {
      n = tokens[i++] === '+' ? n + product() : n - product()
    }

    return n
  }

  if (tokens.length > 256) {
    throw Error()
  }

  const value = sum()

  if (i !== tokens.length || !Number.isFinite(value)) {
    throw Error()
  }

  return Math.round(value * 1e9) / 1e9
}

export function values(table: Table) {
  const cache = new Map<string, string>()
  const active = new Set<string>()

  function cell(row: Row, col: Column): string {
    if (col.kind !== 'formula') {
      return row.cells[col.id] ?? ''
    }

    const key = row.id + ':' + col.id

    if (active.has(key)) {
      throw Error()
    }

    if (cache.has(key)) {
      return cache.get(key)!
    }

    active.add(key)

    try {
      const result = String(
        evaluate(col.formula, (name, op) => {
          const c = table.columns.find(
            (x, i) => name === '[' + x.name + ']' || name.toUpperCase() === letters(i),
          )

          if (!c) {
            throw Error()
          }

          if (!op) {
            return Number(cell(row, c))
          }

          const list = table.rows.map((r) => cell(r, c)).filter(Boolean)

          if (op === 'COUNT') {
            return list.length
          }

          const nums = list.map(Number)

          if (op === 'MIN') {
            return Math.min(...nums)
          }

          if (op === 'MAX') {
            return Math.max(...nums)
          }

          return nums.reduce((a, b) => a + b, 0) / (op === 'AVG' ? nums.length : 1)
        }),
      )

      cache.set(key, result)

      return result
    } finally {
      active.delete(key)
    }
  }

  return (r: Row, c: Column) => {
    try {
      return cell(r, c)
    } catch {
      return '#ERR'
    }
  }
}
