import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  rangeFor,
  overlap,
  percent,
  typingScore,
} from '../src/features/tools/activityModel.ts'
import {
  evaluate,
  values,
  parseRows,
  clipboardRows,
  letters,
} from '../src/features/editors/studio/tableModel.ts'
import {
  day,
  iso,
  canParent,
  canBlock,
  moveTask,
  setDate,
} from '../src/features/editors/studio/planModel.ts'
import { generate, parseDDL } from '../src/features/editors/studio/erdModel.ts'
import {
  bounds,
  duplicateShapes,
  decodeShapes,
  canvasPrefix,
  shape,
} from '../src/features/editors/studio/artModel.ts'

test('time spans cross local day and week boundaries, excluding pauses', () => {
  const now = new Date(2026, 11, 19, 12).getTime()
  const [a, b] = rangeFor('week', now, '', '')

  assert.equal(new Date(a).getDay(), 1)
  assert.equal(new Date(b).getDate(), 21)
  assert.equal(overlap({ start: a - 500, end: a + 100 }, a, b, now), 100)
  assert.equal(overlap({ start: now - 50, end: null }, a, b, now), 50)
  assert.deepEqual(
    rangeFor('range', now, '2026-12-19', '2026-12-19'),
    rangeFor('day', now, '', ''),
  )
})
test('library and typing metrics are bounded', () => {
  assert.equal(percent({ kind: 'game', progress: 40 }), 40)
  assert.equal(percent({ kind: 'book', progress: 2, total: 5 }), 40)
  assert.equal(percent({ kind: 'series', status: 'finished' }), 100)
  assert.deepEqual(typingScore(25, 2, 40, 15), { speed: 100, accuracy: 95 })
})
test('copied table ranges preserve quotes, tabs, line breaks and empty cells', () => {
  const cells = [
    ['A\tB', '"C"', ''],
    ['D\nE', '3', '4'],
  ]

  assert.deepEqual(parseRows(clipboardRows(cells), '\t'), cells)
})

test('canvas clipboard accepts only supported shapes with safe attributes', () => {
  const item = shape('text', 30, 20, 'текст')
  const stored = canvasPrefix + JSON.stringify([item])

  assert.deepEqual(decodeShapes(stored), [item])
  assert.equal(decodeShapes(stored.slice(0, -1)), undefined)
  assert.equal(decodeShapes('hello'), undefined)

  for (const attrs of [
    { kind: 'bad' },
    { text: null },
    { width: -1 },
    { fill: 'url(#remote)' },
    { kind: 'image', src: 'https://example.com/image' },
  ]) {
    assert.equal(
      decodeShapes(canvasPrefix + JSON.stringify([{ ...item, ...attrs }])),
      undefined,
    )
  }
})

test('copied canvas shapes keep group membership with independent identities', () => {
  const a = { ...shape('rect', 10, 20), group: 'one' }
  const b = { ...shape('marker', 1, 1), group: 'one', points: '0,0 1,1' }
  const [first, second, third] = duplicateShapes([a, b, shape('text', 1, 1)], 12, 24)

  assert.notEqual(first.id, a.id)
  assert.notEqual(first.group, a.group)
  assert.equal(first.group, second.group)
  assert.equal(third.group, '')
  assert.equal(first.x, 22)
  assert.equal(first.y, 44)
  assert.equal(second.points, b.points)
})

test('CSV accepts multiline fields, escaped quotes, BOM and clipboard tabs', () => {
  assert.deepEqual(parseRows('\ufeff"a,b",c\r\n"line\n""X""",3\r\n'), [
    ['a,b', 'c'],
    ['line\n"X"', '3'],
  ])
  assert.deepEqual(parseRows('A\tB\n1\t2'), [
    ['A', 'B'],
    ['1', '2'],
  ])
  assert.throws(() => parseRows('"open'))
})
test('table arithmetic has precedence, named columns, aggregates and cycle rejection', () => {
  assert.equal(letters(26), 'AA')
  assert.equal(
    evaluate('=2+3*(-1+5)', () => 0),
    14,
  )
  const rows = [
    { id: 'a', cells: { n: '4' } },
    { id: 'b', cells: { n: '6' } },
  ]
  const columns = [
    { id: 'n', name: 'Value', kind: 'number' },
    {
      id: 'r',
      kind: 'formula',
      formula: '[Value]*2+SUM(A)+COUNT(A)+AVG(A)+MIN(A)+MAX(A)',
    },
  ]

  assert.equal(values({ columns, rows })(rows[0], columns[1]), '35')

  for (const formula of ['B', 'SUM(B)', '1/0', 'alert(1)', 'constructor.constructor()']) {
    columns[1].formula = formula
    assert.equal(values({ columns, rows })(rows[0], columns[1]), '#ERR')
  }
})
test('Gantt and board share inclusive dates, hierarchy and directed cycle checks', () => {
  const t = { number: 1, start: '2024-02-28', due: '2024-03-01' }

  moveTask(t, '2026-12-31')
  assert.equal(t.due, '2027-01-02')
  setDate(t, 'due', '2026-08-03')
  assert.equal(t.start, '2026-08-03')
  assert.equal(iso(day(t.start)), t.start)
  assert.equal(
    canParent(
      [
        { number: 2, parent: 1 },
        { number: 3, parent: 2 },
      ],
      1,
      3,
    ),
    false,
  )
  assert.equal(
    canBlock(
      [
        { source: 1, target: 2, kind: 'blocks' },
        { source: 2, target: 3, kind: 'blocks' },
      ],
      3,
      1,
    ),
    false,
  )
  assert.equal(canBlock([{ source: 1, target: 2, kind: 'related' }], 2, 1), true)
})
test('canvas export bounds include rotated geometry', () => {
  const rect = { ...shape('rect', 50, 50), angle: 90, width: 180, height: 80 }
  const [x, y, width, height] = bounds([rect])

  assert.ok(x < 100 && y < 0 && width > 80 && height > 180)
})

for (const dialect of ['Postgresql', 'MySQL', 'SQLite']) {
  test('composite foreign key preserves the pair order in ' + dialect, async () => {
    const ddl =
      'CREATE TABLE teams (x INTEGER, y INTEGER, PRIMARY KEY (x, y)); CREATE TABLE members (a INTEGER, b INTEGER, FOREIGN KEY (b, a) REFERENCES teams(x, y));'
    const schema = await parseDDL(ddl, dialect)
    const sql = generate({ ...schema, dialect })

    assert.deepEqual(schema.warnings, [])
    assert.equal(sql.match(/FOREIGN KEY/g)?.length, 1)
    assert.ok(
      sql.replace(/["\x60]/g, '').includes('FOREIGN KEY (b, a) REFERENCES teams (x, y)'),
    )
    const {
      tables: [team, members],
    } = await parseDDL(sql, dialect)

    assert.equal(members.fields[0].ref, team.fields[1].id)
    assert.equal(members.fields[1].ref, team.fields[0].id)
    members.fields[0].refGroup = ''
    assert.equal(
      generate({ dialect, tables: [team, members] }).match(/FOREIGN KEY/g)?.length,
      2,
    )
  })

  test('DDL round trip with foreign and composite keys ' + dialect, async () => {
    const ddl =
      'CREATE TABLE users (id INTEGER PRIMARY KEY); CREATE TABLE logs (uid INTEGER NOT NULL, seq INTEGER, PRIMARY KEY (uid, seq), FOREIGN KEY (uid) REFERENCES users(id));'
    const a = await parseDDL(ddl, dialect)

    assert.equal(a.tables.length, 2)
    const b = await parseDDL(generate({ ...a, dialect }), dialect)

    assert.equal(b.tables[1].fields[0].ref, b.tables[0].fields[0].id)
    assert.equal(b.tables[1].fields.filter((f) => f.pk).length, 2)
    assert.equal(b.tables[1].fields[0].required, true)
  })
}
