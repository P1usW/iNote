export const examples = {
  TypeScript: [
    'type Point = { x: number; y: number }\nconst move = (p: Point) => ({\n  ...p, x: p.x + 1,\n})',
    "const names: string[] = ['Ada', 'Sam']\nconst labels = names.map((name) => {\n  return name.toUpperCase()\n})",
  ],
  JavaScript: [
    'const sum = (a, b) => a + b;\nconsole.log(sum(3, 5));',
    'for (const n of [1, 2, 3]) {\n  if (n % 2 !== 0) console.log(n);\n}',
  ],
  Python: [
    "def greet(name):\n    if name:\n        print(f'Hello, {name}!')",
    'values = [n ** 2 for n in range(10)]\nfor value in values:\n    print(value)',
  ],
  Rust: [
    'fn main() {\n    let x = 1_u32;\n    println!("{x}");\n}',
    'fn double(n: i32) -> i32 {\n    n * 2\n}',
  ],
  SQL: [
    'SELECT id, name\nFROM projects\nWHERE archived = 0\nORDER BY name;',
    'SELECT category, SUM(amount)\nFROM entries\nGROUP BY category\nHAVING SUM(amount) > 0;',
  ],
}
export type Metric = { attempts: number; errors: number; ms: number; timed: number }
export type Metrics = Record<string, Metric>
export function recordKey(
  stats: Metrics,
  source: string,
  index: number,
  actual: string,
  delay: number,
) {
  const expected = source[index]

  if (!expected) {
    return
  }

  for (const key of [expected, ...(index ? [source.slice(index - 1, index + 1)] : [])]) {
    const m = (stats[key] ??= { attempts: 0, errors: 0, ms: 0, timed: 0 })

    m.attempts++

    if (actual !== expected) {
      m.errors++
    }

    if (delay > 0 && delay < 5000) {
      m.ms += Math.round(delay)
      m.timed++
    }
  }
}

export function mergeStats(rows: { metrics?: Metrics }[]) {
  const stats: Metrics = {}

  for (const row of rows) {
    for (const [key, value] of Object.entries(row.metrics ?? {})) {
      if (key.length > 2) {
        continue
      }

      const m = (stats[key] ??= { attempts: 0, errors: 0, ms: 0, timed: 0 })

      for (const k of ['attempts', 'errors', 'ms', 'timed'] as const) {
        m[k] += value[k]
      }
    }
  }

  return stats
}

export function rank(stats: Metrics) {
  const weight = (m: Metric) =>
    m.errors / Math.max(1, m.attempts) + m.ms / Math.max(1, m.timed) / 1500

  return Object.entries(stats)
    .filter(([, m]) => m.errors || m.attempts >= 3)
    .sort((a, b) => weight(b[1]) - weight(a[1]))
}

export function practice(stats: Metrics, fallback: string) {
  const keys = rank(stats)
    .slice(0, 8)
    .map(([k]) => k)

  if (!keys.length) {
    return fallback
  }

  return keys
    .flatMap((k, i) => Array.from({ length: Math.max(2, 8 - i) }, () => k))
    .join(' ')
}

export const visibleKey = (v: string) =>
  v.replaceAll('\n', '↵').replaceAll('\t', '⇥').replaceAll(' ', '␣')
