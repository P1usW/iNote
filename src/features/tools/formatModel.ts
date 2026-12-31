import Papa from 'papaparse'
import { parseTree, visit, type ParseError } from 'jsonc-parser'
import { parse as parseYaml, stringify as yaml } from 'yaml'
import { parse as parseToml, stringify as toml } from 'smol-toml'
import { XMLBuilder, XMLParser, XMLValidator } from 'fast-xml-parser'
import type { Table } from '../editors/studio/tableModel'

export const formats = ['JSON', 'YAML', 'XML', 'CSV', 'TOML'] as const
export type Format = (typeof formats)[number]
type Options = { delimiter: string; header: boolean; indent: number }
type Data = Record<string, unknown>
export const separators = [',', ';', '|', '\t']

export function detectSeparator(text: string) {
  return Papa.parse(text, { preview: 5, delimitersToGuess: separators }).meta.delimiter
}

const object = (value: unknown): value is Data =>
  !!value &&
  typeof value === 'object' &&
  !Array.isArray(value) &&
  !(value instanceof Date)
const scalar = (value: unknown) =>
  typeof value === 'string' ? value : (JSON.stringify(value) ?? '')

export function detectFormat(text: string, name = ''): Format {
  const suffix = name.split('.').pop()?.toUpperCase()

  if (suffix === 'YML') {
    return 'YAML'
  }

  const file = formats.find((s) => s === suffix)

  if (file) {
    return file
  }

  const str = text.trim()

  if (str.startsWith('<')) {
    return 'XML'
  }

  if (/^(?:\[[^\]\n]+\]\s*\n)?[\w."'-]+\s*=/.test(str)) {
    return 'TOML'
  }

  if (/^"[^"]*"\s*[,;|\t]/.test(str)) {
    return 'CSV'
  }

  if (/^[{["]|^(null|true|false|-?\d+(\.\d+)?)$/.test(str)) {
    return 'JSON'
  }

  if (/^(---|-\s|[^,\n;]+:\s)/.test(str)) {
    return 'YAML'
  }

  if (/[,;\t|]/.test(str.split('\n')[0])) {
    return 'CSV'
  }

  return 'YAML'
}

function invalid(key: string, line = 1): never {
  throw Object.assign(Error(key), { line })
}

// Formatting JSON can retain all tokens. Other formats rely on the parsed JS value.
export function checkJsonConversion(source: string) {
  const keys: Set<string>[] = []

  visit(source, {
    onObjectBegin() {
      keys.push(new Set())
    },
    onObjectProperty(name, _offset, _length, line) {
      const current = keys.at(-1)!

      if (current.has(name)) {
        invalid('duplicateKey', line + 1)
      }

      current.add(name)
    },
    onObjectEnd() {
      keys.pop()
    },
    onLiteralValue(value, offset, length, line) {
      if (typeof value !== 'number') {
        return
      }

      const token = source.slice(offset, offset + length)
      const digits = token
        .split(/e/i)[0]
        .replace(/[-.]/g, '')
        .replace(/^0+|0+$/g, '')

      if (
        !Number.isFinite(value) ||
        (value === 0 && digits) ||
        (digits.length > 15 && token !== String(value)) ||
        (Number.isInteger(value) && !Number.isSafeInteger(value))
      ) {
        invalid('numberPrecision', line + 1)
      }
    },
  })
}

export function parseData(text: string, format: Format, options: Options): unknown {
  if (text.length > 2000000) {
    invalid('tooLarge')
  }

  switch (format) {
    case 'JSON': {
      try {
        return JSON.parse(text)
      } catch (error) {
        const issues: ParseError[] = []

        parseTree(text, issues, { disallowComments: true })
        const line = text.slice(0, issues[0]?.offset ?? 0).split('\n').length

        throw Object.assign(error as SyntaxError, { line })
      }
    }

    case 'YAML':
      return parseYaml(text, { maxAliasCount: 30, stringKeys: true })
    case 'TOML':
      return parseToml(text)
    case 'XML': {
      const check = XMLValidator.validate(text)

      if (check !== true) {
        invalid(check.err.msg, check.err.line)
      }

      if (/<!DOCTYPE|<!ENTITY/i.test(text)) {
        invalid('xmlDtd')
      }

      return new XMLParser({
        ignoreAttributes: false,
        parseTagValue: false,
        ignoreDeclaration: true,
        trimValues: false,
        tagValueProcessor: (_name, value) => (value.trim() ? value : ''),
      }).parse(text)
    }

    case 'CSV': {
      const data = Papa.parse<string[]>(text.replace(/\r\n?/g, '\n').replace(/\n$/, ''), {
        delimiter: options.delimiter,
        newline: '\n',
      })

      if (data.errors.length) {
        invalid(data.errors[0].message, (data.errors[0].row ?? 0) + 1)
      }

      const [names, ...rows] = data.data

      if (!names) {
        invalid('invalid')
      }

      const mismatch = rows.findIndex((row) => row.length !== names.length)

      if (mismatch >= 0) {
        invalid('csvWidth', mismatch + 2)
      }

      if (
        options.header &&
        (names.some((k) => !k.trim()) || new Set(names).size !== names.length)
      ) {
        invalid('csvHeaderError')
      }

      return (options.header ? rows : data.data).map((row) =>
        Object.fromEntries(
          row.map((v, i) => [options.header ? names[i] : String(i + 1), v]),
        ),
      )
    }
  }
}

export function tableData(value: unknown, flatten: boolean) {
  let nested = false
  const names = new Set<string>()
  const rows = (Array.isArray(value) ? value : [value]).map((item) => {
    const row = new Map<string, string>()

    function collect(key: string, v: unknown, depth: number) {
      if (depth > 60) {
        invalid('tooLarge')
      }

      if (object(v) || Array.isArray(v)) {
        nested = true
      }

      if (flatten && object(v) && Object.keys(v).length) {
        for (const [k, child] of Object.entries(v)) {
          collect(key + '.' + k, child, depth + 1)
        }
      } else {
        if (row.has(key)) {
          invalid('csvCollision')
        }

        names.add(key)

        if (names.size > 1000) {
          invalid('tooLarge')
        }

        row.set(key, scalar(v))
      }
    }

    if (object(item)) {
      for (const [k, v] of Object.entries(item)) {
        collect(k, v, 0)
      }
    } else if (Array.isArray(item)) {
      item.forEach((v, i) => collect(String(i + 1), v, 0))
    } else {
      collect('value', item, 0)
    }

    return row
  })

  return { rows, fields: [...names], nested }
}

export function toCsv(
  data: ReturnType<typeof tableData>,
  options: Options,
  fields: string[],
) {
  if (!fields.length) {
    invalid('csvEmpty')
  }

  if (data.rows.length * fields.length > 1000000) {
    invalid('tooLarge')
  }

  const rows = data.rows.map((row) => fields.map((k) => row.get(k) ?? ''))

  return Papa.unparse(options.header ? [fields, ...rows] : rows, {
    delimiter: options.delimiter,
    newline: '\n',
  })
}

export function toTable(data: ReturnType<typeof tableData>, fields: string[]): Table {
  const columns = fields.map((name, i) => ({
    name,
    id: 'c' + i,
    width: 180,
    kind: 'text' as const,
    formula: '',
    options: '',
  }))

  return {
    version: 1,
    columns,
    rows: data.rows.map((row, i) => ({
      id: 'r' + i,
      cells: Object.fromEntries(columns.map((c) => [c.id, row.get(c.name) ?? ''])),
    })),
  }
}

function xmlKeys(value: unknown, depth = 0) {
  if (depth > 60) {
    invalid('tooLarge')
  }

  if (Array.isArray(value)) {
    for (const child of value) {
      xmlKeys(child, depth + 1)
    }
  } else if (object(value)) {
    for (const [k, v] of Object.entries(value)) {
      if (k !== '#text' && !/^(?:@_)?[\p{L}_][\p{L}\d._:-]*$/u.test(k)) {
        invalid('xmlKey')
      }

      xmlKeys(v, depth + 1)
    }
  }
}

export function serializeData(
  value: unknown,
  format: Exclude<Format, 'CSV'>,
  indent: number,
) {
  switch (format) {
    case 'JSON':
      return JSON.stringify(
        value,
        (_, v: unknown) => {
          if (typeof v === 'number' && !Number.isFinite(v)) {
            invalid('invalid')
          }

          return v
        },
        indent,
      )
    case 'YAML':
      return yaml(value, { indent })
    case 'TOML': {
      const data = object(value) ? value : { items: value }

      JSON.stringify(data, (_, v: unknown) => {
        if (v === null) {
          invalid('tomlNull')
        }

        return v
      })

      return toml(data)
    }

    case 'XML': {
      xmlKeys(value)
      const single =
        object(value) &&
        Object.keys(value).length === 1 &&
        !Array.isArray(Object.values(value)[0])
      const data = single
        ? value
        : { root: Array.isArray(value) ? { item: value } : value }
      const output = new XMLBuilder({
        format: true,
        indentBy: ' '.repeat(indent),
        ignoreAttributes: false,
      }).build(data)

      if (XMLValidator.validate(output) !== true) {
        invalid('xmlKey')
      }

      return output
    }
  }
}

export function issue(error: unknown, source: string) {
  const detail = error as {
    line?: number
    linePos?: { line: number }[]
    message?: string
  }
  const message = detail?.message ?? String(error)
  const pos = Number(message.match(/position (\d+)/)?.[1] ?? 0)
  const line =
    detail?.line ??
    detail?.linePos?.[0]?.line ??
    Number(message.match(/line (\d+)/i)?.[1] ?? source.slice(0, pos).split('\n').length)

  return { message, line, fragment: source.split('\n')[line - 1]?.slice(0, 140) }
}
