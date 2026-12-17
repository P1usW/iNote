export function base64(bytes: Uint8Array) {
  let raw = ''

  for (let i = 0; i < bytes.length; i += 32768) {
    raw += String.fromCharCode(...bytes.subarray(i, i + 32768))
  }

  return btoa(raw)
}

const decoder = new TextDecoder('utf-8', { fatal: true })

export function codec(value: string, type: string, decode: boolean) {
  const bytes = new TextEncoder().encode(value)

  if (type === 'URL') {
    return decode ? decodeURIComponent(value) : encodeURIComponent(value)
  }

  if (type === 'HTML') {
    if (decode) {
      const el = document.createElement('textarea')

      return value.replace(/&(?:#(?:x[\da-f]+|\d+)|[a-z\d]+);/gi, (entity) => {
        el.innerHTML = entity

        return el.value
      })
    }

    const entities: Record<string, string> = {
      '&': '&amp;',
      '<': '&lt;',
      '>': '&gt;',
      '"': '&quot;',
      "'": '&#39;',
    }

    return value.replace(/[&<>"']/g, (ch) => entities[ch])
  }

  if (type === 'Unicode') {
    return decode
      ? value.replace(/\\u([\da-f]{4})/gi, (_, code) =>
          String.fromCharCode(parseInt(code, 16)),
        )
      : value
          .split('')
          .map((c) => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0'))
          .join('')
  }

  if (type === 'HEX') {
    if (!decode) {
      return [...bytes].map((n) => n.toString(16).padStart(2, '0')).join(' ')
    }

    const h = value.replace(/\s/g, '')

    if (!/^([\da-f]{2})*$/i.test(h)) {
      throw Error()
    }

    return decoder.decode(Uint8Array.from(h.match(/../g) || [], (c) => parseInt(c, 16)))
  }

  if (decode) {
    const data =
      type === 'Base64URL' ? value.replaceAll('-', '+').replaceAll('_', '/') : value

    return decoder.decode(Uint8Array.from(atob(data), (c) => c.charCodeAt(0)))
  }

  const result = base64(bytes)

  return type === 'Base64URL'
    ? result.replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '')
    : result
}

export function jwt(token: string) {
  const parts = token.trim().split('.')

  if (parts.length !== 3 || !parts.every((s) => /^[a-z0-9_-]*$/i.test(s))) {
    throw Error()
  }

  const [header, payload] = parts
    .slice(0, 2)
    .map((p) => JSON.parse(codec(p, 'Base64URL', true)))

  if ([header, payload].some((x) => !x || typeof x !== 'object' || Array.isArray(x))) {
    throw Error()
  }

  return { header, payload }
}

export function matchText(pattern: string, flags: string, text: string, sub: string) {
  const re = new RegExp(pattern, flags)
  const found: { start: number; end: number; groups: string[] }[] = []
  const matches = flags.includes('g') ? text.matchAll(re) : [re.exec(text)]

  for (const m of matches) {
    if (!m) {
      break
    }

    if (found.length === 5000) {
      throw Error('tooLarge')
    }

    found.push({ start: m.index, end: m.index + m[0].length, groups: m.slice(1) })
  }

  return { found, result: text.replace(re, sub) }
}

export function csv(rows: (string | number | boolean)[][]) {
  return rows
    .map((row) =>
      row
        .map((v) => {
          const str =
            typeof v === 'string' && /^[=+\-@\t\r]/.test(v) ? "'" + v : String(v)

          return '"' + str.replaceAll('"', '""') + '"'
        })
        .join(','),
    )
    .join('\r\n')
}

export const types = [
  'first',
  'last',
  'email',
  'phone',
  'UUID',
  'date',
  'number',
  'string',
  'boolean',
  'choice',
]
export interface Field {
  name: string
  type: string
  options: string
}
export function generate(
  fields: Field[],
  count: number,
  language: string,
  format: string,
) {
  if (
    !Number.isInteger(count) ||
    count < 1 ||
    count > 10000 ||
    !fields.length ||
    fields.length > 50 ||
    new Set(fields.map((f) => f.name.trim())).size !== fields.length ||
    fields.some(
      (f) =>
        !f.name.trim() || (f.type === 'choice' && !f.options.replaceAll(',', '').trim()),
    )
  ) {
    throw Error()
  }

  const pick = (a: string[]) => a[Math.floor(Math.random() * a.length)]
  const ru = language === 'ru'
  const values: Record<string, () => string | number | boolean> = {
    first: () =>
      pick(
        ru
          ? ['Иван', 'Саша', 'Алексей', 'Мария', 'Ирина', 'Виктор', 'Анна', 'Денис']
          : ['Oliver', 'James', 'Alex', 'Emily', 'Nina', 'Alan', 'Mia', 'Sarah'],
      ),
    last: () =>
      pick(
        ru
          ? [
              'Мельник',
              'Фролов',
              'Смирнова',
              'Романова',
              'Ким',
              'Иванов',
              'Петров',
              'Шевченко',
            ]
          : ['Smith', 'Brown', 'King', 'Chen', 'Miller', 'Lee', 'Wilson', 'Cole'],
      ),
    email: () => 'user' + Math.floor(Math.random() * 1e7) + '@example.com',
    phone: () =>
      '+1-202-555-01' + String(Math.floor(Math.random() * 100)).padStart(2, '0'),
    UUID: () => crypto.randomUUID(),
    date: () => new Date(Math.random() * Date.now()).toISOString().slice(0, 10),
    number: () => Math.floor(Math.random() * 10000),
    string: () => crypto.randomUUID().slice(0, 8),
    boolean: () => Math.random() > 0.5,
  }
  const keys = fields.map((f) => f.name.trim())
  const generators = fields.map((f) => {
    const options = f.options
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean)

    return f.type === 'choice' ? () => pick(options) : values[f.type]
  })
  const rows = Array.from({ length: count }, () => generators.map((fn) => fn()))

  return format === 'CSV'
    ? csv([keys, ...rows])
    : JSON.stringify(
        rows.map((row) => Object.fromEntries(keys.map((k, i) => [k, row[i]]))),
        null,
        2,
      )
}
