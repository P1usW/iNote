type Fn = (x: number) => number
export function parseFormula(input: string, degrees = false): Fn {
  const ratio = degrees ? Math.PI / 180 : 1
  const functions: Record<string, Fn> = {
    sin: (x) => Math.sin(x * ratio),
    cos: (x) => Math.cos(x * ratio),
    tan: (x) => Math.tan(x * ratio),
    sqrt: Math.sqrt,
    abs: Math.abs,
    ln: Math.log,
    log: Math.log10,
    exp: Math.exp,
  }
  const source = input.toLowerCase().replace(/^\s*y\s*=/, '')
  const tokens = source.match(/(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?|[a-z]+|[^\s]/g) || []

  if (tokens.length > 120) {
    throw Error()
  }

  let i = 0

  function group(): Fn {
    if (tokens[i++] !== '(') {
      throw Error()
    }

    const inner = expression(0)

    if (tokens[i++] !== ')') {
      throw Error()
    }

    return inner
  }

  function expression(priority: number): Fn {
    const token = tokens[i++]
    let left: Fn

    if (token === '-' || token === '+') {
      const inner = expression(3)

      left = (x) => (token === '-' ? -inner(x) : inner(x))
    } else if (token === '(') {
      i--
      left = group()
    } else if (token === 'x') {
      left = (x) => x
    } else if (Object.hasOwn(functions, token)) {
      const arg = group()

      left = (x) => functions[token](arg(x))
    } else {
      const value = token === 'pi' ? Math.PI : token === 'e' ? Math.E : Number(token)

      if (!Number.isFinite(value)) {
        throw Error()
      }

      left = () => value
    }

    while (i < tokens.length) {
      const op = tokens[i]
      const p =
        op === '^' ? 3 : op === '*' || op === '/' ? 2 : op === '+' || op === '-' ? 1 : 0

      if (!p || p < priority) {
        break
      }

      i++
      const right = expression(p + (op === '^' ? 0 : 1))
      const prev: Fn = left

      left = (x) =>
        op === '^'
          ? prev(x) ** right(x)
          : op === '*'
            ? prev(x) * right(x)
            : op === '/'
              ? prev(x) / right(x)
              : op === '+'
                ? prev(x) + right(x)
                : prev(x) - right(x)
    }

    return left
  }

  const fn = expression(0)

  if (i !== tokens.length) {
    throw Error()
  }

  return fn
}
