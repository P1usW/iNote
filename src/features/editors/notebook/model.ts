import {
  abs,
  add,
  cos,
  createUnit,
  cross,
  det,
  divide,
  dot,
  exp,
  flatten,
  inv,
  isAccessorNode,
  isArrayNode,
  isConstantNode,
  isFunctionNode,
  isOperatorNode,
  isParenthesisNode,
  isSymbolNode,
  isUnit,
  log,
  log10,
  max,
  mean,
  min,
  multiply,
  norm,
  parse,
  pow,
  sin,
  sqrt,
  subtract,
  sum,
  tan,
  transpose,
  unaryMinus,
  unit,
  type MathNode,
  Unit,
} from 'mathjs'

export type Formula = { id: string; kind: 'formula'; formula: string; unit: string }
export type Table = { id: string; kind: 'table'; name: string; rows: string[][] }
export type Plot = {
  id: string
  kind: 'plot'
  formula: string
  from: string
  to: string
  color: string
  degrees: boolean
}
export type Block = Formula | Table | Plot | { id: string; kind: 'text'; text: string }
export type Notebook = { version: 1; blocks: Block[] }
export type Curve = { from: number; to: number; values: number[] }
export type Problem = {
  kind: 'syntax' | 'unknown' | 'units' | 'source' | 'range' | 'limit' | 'number'
  detail: string
}
export type Result = { tex?: string; value?: string; error?: Problem; curve?: Curve }

type Scalar = number | Unit
type Value = Scalar | Scalar[] | Scalar[][]
type Context = { args: Value[]; degrees: boolean; left: number }
type Expression = (c: Context) => Value
type Binding = { value: Value } | { fn: Expression; arity: number } | { failed: number }
type Scope = Map<string, Binding>

const alpha = parse.isAlpha

parse.isAlpha = (c, p, n) => /[а-яё]/i.test(c) || alpha(c, p, n)

if (!Unit.isValuelessUnit('RUB')) {
  createUnit('RUB')
}

const aliases: Record<string, string> = {
  м: 'm',
  км: 'km',
  см: 'cm',
  мм: 'mm',
  дм: 'dm',
  с: 's',
  сек: 's',
  мин: 'min',
  ч: 'h',
  сут: 'day',
  кг: 'kg',
  г: 'g',
  мг: 'mg',
  т: 'tonne',
  л: 'L',
  мл: 'mL',
  рад: 'rad',
  град: 'deg',
  Н: 'N',
  Па: 'Pa',
  кПа: 'kPa',
  МПа: 'MPa',
  Дж: 'J',
  кДж: 'kJ',
  Вт: 'W',
  кВт: 'kW',
  В: 'V',
  А: 'A',
  Ом: 'ohm',
  Гц: 'Hz',
  руб: 'RUB',
}
const labels = new Map(Object.entries(aliases).map(([ru, en]) => [en, ru]))

labels.set('s', 'с')
labels.set('RUB', '₽')
const allowedUnits = new Set([
  ...labels.keys(),
  'ms',
  'us',
  'ft',
  'in',
  'yd',
  'mi',
  'lb',
  'oz',
  'gal',
  'K',
  'bar',
  'kWh',
  'mph',
  'kmh',
  'l',
  'mAh',
  'kHz',
  'MHz',
  'GHz',
  'mol',
  'kN',
])
const identifier = /^[\p{L}_][\p{L}_0-9]*$/u

function unitSymbol(name: string) {
  const u = Object.hasOwn(aliases, name) ? aliases[name] : name

  return allowedUnits.has(u) ? u : undefined
}

const math = {
  add,
  subtract,
  multiply,
  divide,
  pow,
  unaryMinus,
  unaryPlus: (v: Value) => v,
  sqrt,
  abs,
  sin,
  cos,
  tan,
  exp,
  log: log10,
  ln: log,
  inv,
  transpose,
  det,
  norm,
  dot,
  cross,
  sum,
  mean,
  min,
  max,
  flatten,
}
const operations = new Set([
  'add',
  'subtract',
  'multiply',
  'divide',
  'pow',
  'unaryMinus',
  'unaryPlus',
])

function fail(kind: Problem['kind'], detail = ''): never {
  throw { kind, detail }
}

function normalize(source: string) {
  // Commas delimit matrix columns and indices. Scalar input accepts decimal commas.
  return source
    .trim()
    .replace(/[×·]/g, '*')
    .replace(/÷/g, '/')
    .replace(/−/g, '-')
    .replace(/²/g, '^2')
    .replace(/³/g, '^3')
    .replace(/√/g, 'sqrt')
    .replace(/π/g, 'pi')
    .replace(/₽/g, 'RUB')
    .replace(/(\d)[ \u00a0\u202f](?=\d{3}(?!\d))/g, '$1')
    .replace(/\[[^\]]*\]|[\p{L}_][\p{L}_0-9]*\([^()]*\)|\d,\d/gu, (token) =>
      /^\d,\d$/.test(token) ? token.replace(',', '.') : token,
    )
}

function parsed(text: string) {
  if (!text || text.length > 2048) {
    fail(text ? 'limit' : 'syntax')
  }

  return parse(normalize(text))
}

function symbolTex(name: string) {
  const [base, ...sub] = name.split('_')
  const label = base === 'pi' ? '\\pi' : base === 'RUB' ? '\\text{₽}' : base

  return ' {' + label + (sub.length ? '_{' + sub.join('\\_') + '}' : '') + '}'
}

function typeset(node: MathNode) {
  return node.toTex({
    handler: (child: MathNode) => {
      if (isSymbolNode(child) && identifier.test(child.name)) {
        return symbolTex(child.name)
      }
    },
  })
}

function checked(value: unknown): Value {
  if (Array.isArray(value)) {
    const rows = Array.isArray(value[0]) ? value : [value]
    const columns = rows[0].length

    if (rows.length > 100 || columns > 100 || !columns) {
      fail('limit')
    }

    for (const row of rows) {
      if (!Array.isArray(row) || row.length !== columns) {
        fail('number')
      }

      for (const cell of row) {
        if (Array.isArray(cell)) {
          fail('number')
        }

        checked(cell)
      }
    }

    return value as Value
  }

  if (
    (typeof value === 'number' && Number.isFinite(value)) ||
    (isUnit(value) && Number.isFinite(value.value))
  ) {
    return value
  }

  fail('number')
}

function unitName(v: Value) {
  return isUnit(v) ? v.formatUnits() : '1'
}

function operation(name: string, args: Value[], c: Context) {
  if (--c.left < 0 || !Object.hasOwn(math, name) || args.length === 0) {
    fail('limit')
  }

  const [a, b] = args

  if (name === 'add' || name === 'subtract') {
    if ((isUnit(a) || isUnit(b)) && !(isUnit(a) && isUnit(b) && a.equalBase(b))) {
      fail('units', unitName(a) + ' ↔ ' + unitName(b))
    }
  }

  if (
    name === 'pow' &&
    Array.isArray(a) &&
    (typeof b !== 'number' || !Number.isInteger(b) || Math.abs(b) > 64)
  ) {
    fail('limit')
  }

  if (c.degrees && ['sin', 'cos', 'tan'].includes(name) && typeof a === 'number') {
    args[0] = (a * Math.PI) / 180
  }

  const run = math[name as keyof typeof math] as (...args: Value[]) => unknown

  return checked(run(...args))
}

// Compile only arithmetic nodes into closures. No property lookup, JS evaluation,
// assignment, ranges or access to the mathjs namespace from imported documents.
function compile(node: MathNode, scope: Scope, params: string[] = []): Expression {
  const child = (n: MathNode) => compile(n, scope, params)

  if (isParenthesisNode(node)) {
    return child(node.content)
  }

  if (isConstantNode(node) && typeof node.value === 'number') {
    const value = checked(node.value)

    return () => value
  }

  if (isSymbolNode(node)) {
    const name = node.name
    const index = params.indexOf(name)

    if (index >= 0) {
      return (c) => c.args[index]
    }

    const binding = scope.get(name)

    if (binding && 'failed' in binding) {
      fail('source', String(binding.failed))
    }

    if (binding && 'value' in binding) {
      return () => binding.value
    }

    if (name === 'pi' || name === 'e') {
      return () => (name === 'pi' ? Math.PI : Math.E)
    }

    const u = unitSymbol(name)

    if (u) {
      const value = unit(1, u)

      return () => value
    }

    fail('unknown', name)
  }

  if (isArrayNode(node)) {
    const parts = node.items.map(child)

    return (c) => checked(parts.map((fn) => fn(c)))
  }

  if (isAccessorNode(node) && !node.index.dotNotation) {
    const source = child(node.object)
    const indices = node.index.dimensions.map(child)

    return (c) => {
      let result = source(c)

      for (const index of indices) {
        const i = index(c)

        if (
          typeof i !== 'number' ||
          !Number.isInteger(i) ||
          !Array.isArray(result) ||
          i < 1 ||
          i > result.length
        ) {
          fail('number')
        }

        result = result[i - 1]
      }

      return result
    }
  }

  if (isOperatorNode(node) && operations.has(node.fn)) {
    // "12 s" denotes seconds even after defining distance s. "12 × s" uses the variable.
    const [left, right] = node.args

    if (node.implicit && isConstantNode(left) && isSymbolNode(right)) {
      const u = unitSymbol(right.name)

      if (u && typeof left.value === 'number') {
        const quantity = checked(unit(left.value, u))

        return () => quantity
      }
    }

    const args = node.args.map(child)

    return (c) =>
      operation(
        node.fn,
        args.map((fn) => fn(c)),
        c,
      )
  }

  if (isFunctionNode(node) && isSymbolNode(node.fn)) {
    const name = node.fn.name
    const args = node.args.map(child)
    const binding = scope.get(name)

    if (binding && 'failed' in binding) {
      fail('source', String(binding.failed))
    }

    if (binding && 'fn' in binding && args.length === binding.arity) {
      return (c) => {
        if (--c.left < 0) {
          fail('limit')
        }

        const values = args.map((fn) => fn(c))
        const before = c.args

        c.args = values

        try {
          return binding.fn(c)
        } finally {
          c.args = before
        }
      }
    }

    if (!binding && Object.hasOwn(math, name) && !operations.has(name)) {
      return (c) =>
        operation(
          name,
          args.map((fn) => fn(c)),
          c,
        )
    }

    fail('unknown', name)
  }

  fail('syntax')
}

function render(value: Value, output: string, ru: boolean): string {
  if (Array.isArray(value)) {
    return (
      '[' + value.map((item) => render(item, output, ru)).join(ru ? '; ' : ', ') + ']'
    )
  }

  const requested = normalize(output).replace(/\p{L}+/gu, (word) =>
    Object.hasOwn(aliases, word) ? aliases[word] : word,
  )

  if (requested) {
    if (!isUnit(value)) {
      fail('units', '1 ↔ ' + output)
    }

    try {
      value = value.to(requested)
    } catch {
      fail('units', unitName(value) + ' ↔ ' + output)
    }
  }

  if (!requested && isUnit(value)) {
    const simpler = value.simplify()

    if (simpler.units.length < value.units.length) {
      value = simpler
    }
  }

  const raw = isUnit(value) ? value.toNumber() : value
  const digits = Number(raw.toPrecision(12)).toString()
  const units = isUnit(value)
    ? value
        .formatUnits()
        .replace(/\s*\/\s*/g, '/')
        .replace(/\s+/g, '·')
        .replace(/[a-zA-Z]+/g, (name) => (ru ? (labels.get(name) ?? name) : name))
        .replace(/\^2\b/g, '²')
        .replace(/\^3\b/g, '³')
    : ''

  return (ru ? digits.replace('.', ',') : digits) + (units ? ' ' + units : '')
}

function plot(block: Plot, scope: Scope, c: Context, result: Result) {
  const from = compile(parsed(block.from), scope)(c)
  const to = compile(parsed(block.to), scope)(c)

  if (
    typeof from !== 'number' ||
    typeof to !== 'number' ||
    to <= from ||
    !Number.isFinite(to - from)
  ) {
    fail('range')
  }

  const node = parsed(block.formula.replace(/^y\s*=/, ''))
  const fn = compile(node, scope, ['x'])
  const values: number[] = []

  c.degrees = block.degrees
  result.tex = 'y = ' + typeset(node)

  for (let i = 0; i <= 320; i++) {
    c.args = [from + ((to - from) * i) / 320]

    try {
      const y = fn(c)

      values.push(typeof y === 'number' ? y : NaN)
    } catch (e) {
      if ((e as Problem).kind !== 'number') {
        throw e
      }

      values.push(NaN)
    }
  }

  if (!values.some(Number.isFinite)) {
    fail('number')
  }

  result.curve = { from, to, values }
}

export function calculate(blocks: Block[], ru = false): Result[] {
  const scope: Scope = new Map()

  return blocks.map((block, i) => {
    const result: Result = {}
    const c: Context = { args: [], degrees: false, left: 100000 }
    let name = ''

    try {
      if (block.kind === 'text') {
        return result
      }

      if (block.kind === 'plot') {
        plot(block, scope, c, result)

        return result
      }

      if (block.kind === 'table') {
        name = block.name.trim()

        if (!identifier.test(name)) {
          fail('syntax')
        }

        if (block.rows.every((row) => row.every((cell) => !cell.trim()))) {
          scope.set(name, { failed: i + 1 })

          return result
        }

        const value = checked(
          block.rows.map((row) => row.map((cell) => compile(parsed(cell), scope)(c))),
        )

        scope.set(name, { value })
        result.value = render(value, '', ru)

        return result
      }

      const line = block.formula.trim()

      if (!line) {
        return result
      }

      const split = line.indexOf(':=')
      const left = split < 0 ? '' : line.slice(0, split).trim()
      const assignment = left.match(/^([\p{L}_][\p{L}_0-9]*)\s*(?:\(([^()]*)\))?$/u)
      const body =
        split < 0 ? line.replace(/=$/, '').trim() : line.slice(split + 2).trim()

      if (split >= 0 && !assignment) {
        fail('syntax')
      }

      name = assignment?.[1] ?? ''
      const params = assignment?.[2]?.split(',').map((p) => p.trim()) ?? []

      if (
        params.some((p) => !identifier.test(p)) ||
        new Set(params).size !== params.length
      ) {
        fail('syntax')
      }

      const node = parsed(body)
      const fn = compile(node, scope, params)
      const lhs = name
        ? symbolTex(name) +
          (params.length ? '(' + params.map(symbolTex).join(',') + ')' : '') +
          ' := '
        : ''

      result.tex = lhs + typeset(node)

      if (params.length) {
        scope.set(name, { fn, arity: params.length })
      } else {
        const value = fn(c)

        result.value = render(value, block.unit, ru)

        if (name) {
          scope.set(name, { value })
        }
      }
    } catch (e) {
      const error = e as Problem

      result.error = error?.kind ? error : { kind: 'syntax', detail: '' }

      if (name) {
        scope.set(name, {
          failed: error?.kind === 'source' ? Number(error.detail) : i + 1,
        })
      }
    }

    return result
  })
}
