import { parseTree, type Node, type ParseError } from 'jsonc-parser'

export interface Branch {
  key: string
  path: string
  start: number
  end: number
  children: Branch[]
  label: string
}
export function jsonData(source: string) {
  const errors: ParseError[] = []
  let root: Node | undefined

  try {
    root = parseTree(source, errors, { disallowComments: true })
  } catch {
    return { error: 'tooLarge' }
  }

  if (!root || errors.length) {
    const pos = errors[0]?.offset || 0
    const lines = source.slice(0, pos).split('\n')

    return { error: 'invalid', line: lines.length, column: lines.at(-1)!.length + 1, pos }
  }

  const slice = (node: Node) => source.slice(node.offset, node.offset + node.length)

  function branch(n: Node, key: string, path: string, depth: number): Branch {
    if (depth > 120) {
      throw Error()
    }

    const children = (n.children || []).map((child, i) => {
      if (child.type === 'property') {
        const [k, v] = child.children!
        const part = /^[a-zA-Z_$][\w$]*$/.test(k.value)
          ? '.' + k.value
          : '[' + slice(k) + ']'

        return branch(v, k.value, path + part, depth + 1)
      }

      return branch(child, String(i), path + '[' + i + ']', depth + 1)
    })

    return {
      key,
      path,
      start: n.offset,
      end: n.offset + n.length,
      children,
      label: children.length
        ? (n.type === 'array' ? '[ ]' : '{ }') + ' · ' + children.length
        : slice(n),
    }
  }

  try {
    return { root: branch(root, '$', '$', 0) }
  } catch {
    return { error: 'tooLarge' }
  }
}

export function prettyJson(source: string, compact = false, width = 2, limit = Infinity) {
  // Keep number tokens intact, including identifiers larger than Number.MAX_SAFE_INTEGER.
  let indent = 0
  let prev = ''
  const line = () => (compact ? '' : '\n' + ' '.repeat(width * indent))
  let result = ''

  for (const [token] of source.matchAll(/"(?:\\.|[^"\\])*"|[^\s]/g)) {
    if (indent > 120 || result.length > limit) {
      throw Error('tooLarge')
    }

    if (token === '}' || token === ']') {
      indent--

      if (prev !== '{' && prev !== '[') {
        result += line()
      }
    } else if (prev === '{' || prev === '[' || prev === ',') {
      result += line()
    }

    result += token === ':' && !compact ? ': ' : token

    if (token === '{' || token === '[') {
      indent++
    }

    prev = token
  }

  return result
}
