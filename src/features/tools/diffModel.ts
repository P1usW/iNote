import { diffArrays, diffChars } from 'diff'
import { parseTree, type Node, type ParseError } from 'jsonc-parser'

export type DiffOptions = { spaces: boolean; fold: boolean; json: boolean }
export type Piece = { value: string; changed: boolean }
export type Side = { number: number; text: string; pieces: Piece[] }
export type DiffRow = { left?: Side; right?: Side; changed: boolean }

function entries(source: string, json: boolean) {
  if (!json) {
    return source ? source.split(/\r\n?|\n/) : []
  }

  const errors: ParseError[] = []
  const root = parseTree(source, errors, { disallowComments: true })

  if (!root || errors.length) {
    throw new SyntaxError()
  }

  const out: string[] = []
  let length = 0

  function visit(node: Node, path: string, depth: number) {
    if (depth > 120 || out.length >= 15000) {
      throw Error('tooLarge')
    }

    if (node.type === 'array' && node.children?.length) {
      node.children.forEach((v, i) => visit(v, path + '[' + i + ']', depth + 1))
    } else if (node.type === 'object' && node.children?.length) {
      const properties = node.children.map((child) => child.children!)

      properties.sort(([a], [b]) => (a.value < b.value ? -1 : a.value > b.value ? 1 : 0))

      for (const [name, value] of properties) {
        const key: string = name.value
        const suffix = /^[a-zA-Z_$][\w$]*$/.test(key)
          ? '.' + key
          : '[' + JSON.stringify(key) + ']'

        visit(value, path + suffix, depth + 1)
      }
    } else {
      const line = path + ' = ' + literal(node, source)

      length += line.length

      if (length > 4000000) {
        throw Error('tooLarge')
      }

      out.push(line)
    }
  }

  visit(root, '$', 0)

  return out
}

function literal(node: Node, source: string) {
  if (node.type === 'array' || node.type === 'object') {
    return node.type === 'array' ? '[]' : '{}'
  }

  if (node.type === 'number') {
    const token = source.slice(node.offset, node.offset + node.length)

    // Keep digits that would be rounded or lost when converted to a JS number.
    if (
      !Number.isFinite(node.value) ||
      token.length > 15 ||
      (node.value === 0 && /[1-9]/.test(token.split(/e/i)[0]))
    ) {
      return token
    }
  }

  return JSON.stringify(node.value)
}

export function compareText(a: string, b: string, options: DiffOptions) {
  const left = entries(a, options.json)
  const right = entries(b, options.json)

  if (left.length > 15000 || right.length > 15000) {
    throw Error('tooLarge')
  }

  const normalize = (text: string) => {
    const value = options.spaces ? text.replace(/\s+/g, '') : text

    return options.fold ? value.toLowerCase() : value
  }

  const changes = diffArrays(left.map(normalize), right.map(normalize), {
    timeout: 400,
    maxEditLength: 5000,
  })

  if (!changes) {
    throw Error('tooLarge')
  }

  const rows: DiffRow[] = []
  let i = 0
  let j = 0
  let added = 0
  let removed = 0
  let modified = 0
  const hunks: number[] = []

  function side(lines: string[], index: number): Side {
    const text = lines[index]

    return { text, number: index + 1, pieces: [{ value: text, changed: false }] }
  }

  for (let n = 0; n < changes.length; n++) {
    const change = changes[n]

    if (!change.added && !change.removed) {
      for (let k = 0; k < change.count; k++) {
        rows.push({ left: side(left, i++), right: side(right, j++), changed: false })
      }

      continue
    }

    hunks.push(rows.length)
    const deleted = change.removed ? change.count : 0
    const inserted = change.added
      ? change.count
      : changes[n + 1]?.added
        ? changes[++n].count
        : 0

    modified += Math.min(deleted, inserted)
    removed += Math.max(0, deleted - inserted)
    added += Math.max(0, inserted - deleted)

    for (let k = 0; k < Math.max(deleted, inserted); k++) {
      const before = k < deleted ? side(left, i++) : undefined
      const after = k < inserted ? side(right, j++) : undefined

      if (before && after) {
        const pieces = diffChars(before.text, after.text, {
          maxEditLength: 300,
          timeout: 10,
          ignoreCase: options.fold,
        })

        if (pieces) {
          let l = 0
          let r = 0

          before.pieces = []
          after.pieces = []

          for (const p of pieces) {
            if (!p.added) {
              before.pieces.push({
                value: before.text.slice(l, l + p.value.length),
                changed: !!p.removed,
              })
              l += p.value.length
            }

            if (!p.removed) {
              after.pieces.push({
                value: after.text.slice(r, r + p.value.length),
                changed: !!p.added,
              })
              r += p.value.length
            }
          }
        }
      }

      rows.push({ left: before, right: after, changed: true })
    }
  }

  return { rows, added, removed, modified, hunks }
}
