import { test } from 'node:test'
import assert from 'node:assert/strict'
import { calculate } from '../src/features/editors/notebook/model.ts'
import { clip, positions } from '../src/features/editors/pdf/model.ts'

const formula = (formula, unit = '') => ({ kind: 'formula', formula, unit })
const lines = (...source) => source.map((s) => formula(s))

test('distance, time, derived units and editing a parameter', () => {
  const sheet = [
    ...lines('s := 150 м', 't := 12 с', 'v := s / t'),
    formula('v =', 'км/ч'),
  ]
  const results = calculate(sheet, true)

  assert.deepEqual(
    results.map((r) => r.value),
    ['150 м', '12 с', '12,5 м/с', '45 км/ч'],
  )
  assert.match(results[2].tex, /frac/)
  sheet[1].formula = 't := 6 с'
  assert.equal(calculate(sheet, true)[3].value, '90 км/ч')
  assert.equal(calculate(sheet)[3].value, '90 km/h')
  const english = lines('s := 150 m', 't := 12 s', 's / t =', '2 × s =')

  assert.deepEqual(
    calculate(english).map((r) => r.value),
    ['150 m', '12 s', '12.5 m/s', '300 m'],
  )
  assert.equal(calculate([formula('1 km + 50 m', 'm')])[0].value, '1050 m')
})

test('localized decimal, currency per area and percentage', () => {
  const sheet = lines(
    'Длина := 6 м',
    'Ширина := 4,5 м',
    'Запас := 10 %',
    'Цена := 1 800 ₽/м²',
    'Площадь := Длина × Ширина',
    'Стоимость := Площадь × (1 + Запас) × Цена',
  )
  const results = calculate(sheet, true)

  assert.equal(results[4].value, '27 м²')
  assert.equal(results[5].value, '53460 ₽')
  sheet[1].formula = 'Ширина := 3 м'
  assert.equal(calculate(sheet, true)[5].value, '35640 ₽')
})

test('invalid redefinition poisons only its dependents and identifies the first broken block', () => {
  const sheet = lines(
    'a := 10',
    'a := 1 m + 2 s',
    'f(x) := a × x',
    'b := f(3)',
    'b / 2 =',
    '√(9) + sin(π / 2)',
    'v := 3 m',
  )
  const results = calculate([...sheet, formula('v =', 's')])

  assert.deepEqual(results[1].error, { kind: 'units', detail: 'm ↔ s' })

  for (const i of [2, 3, 4]) {
    assert.deepEqual(results[i].error, { kind: 'source', detail: '2' })
    assert.equal(results[i].value, undefined)
  }

  assert.equal(results[5].value, '4')
  assert.equal(results[7].error.kind, 'units')
  sheet[1].formula = 'a := 2'
  assert.equal(calculate(sheet)[4].value, '3')
})

test('table values, sets, matrices, functions and one-based indexing', () => {
  const empty = { kind: 'table', name: 'A', rows: [['']] }
  const blank = calculate([empty, formula('sum(flatten(A))')])

  assert.equal(blank[0].error, undefined)
  assert.deepEqual(blank[1].error, { kind: 'source', detail: '1' })

  const table = {
    kind: 'table',
    name: 'A',
    rows: [
      ['2', '3'],
      ['0', '4'],
    ],
  }
  const sheet = [
    table,
    ...lines(
      'det(A)',
      'transpose(A)',
      'A[1,2]',
      'sum(flatten(A))',
      'A * [2, 1]',
      'g(x,y) := x^2+y',
      'x_1 := g(3,4)',
      'A[0,1]',
    ),
  ]

  assert.deepEqual(
    calculate(sheet).map((r) => r.value),
    [
      '[[2, 3], [0, 4]]',
      '8',
      '[[2, 0], [3, 4]]',
      '3',
      '9',
      '[7, 4]',
      undefined,
      '13',
      undefined,
    ],
  )
  table.rows[0][0] = '5'
  assert.equal(calculate(sheet)[1].value, '20')
})

test('plot range, live function parameters and degrees', () => {
  const graph = { kind: 'plot', formula: 'f(x)', from: '−5', to: '5', degrees: false }
  const sheet = [...lines('a := 2', 'b := 3', 'f(x) := a × x² + b'), graph]
  const points = calculate(sheet)[3].curve.values

  assert.equal(points[0], 53)
  assert.equal(points[160], 3)
  sheet[0].formula = 'a := -1'
  assert.equal(calculate(sheet)[3].curve.values[320], -22)
  assert.equal(
    calculate([
      { ...graph, formula: 'sin(x)', to: '90', degrees: true },
    ])[0].curve.values.at(-1),
    1,
  )
  assert.equal(calculate([{ ...graph, from: '10' }])[0].error.kind, 'range')
})

test('untrusted notebooks support only math nodes and bounded operations', () => {
  const sheet = lines(
    'evil := evaluate("3")',
    'import(1)',
    'x=12',
    'this.constructor',
    '[1:10000000]',
    '[1, 0; 0, 1]^99999',
    '1/0',
    '2+2',
  )

  assert.deepEqual(
    calculate(sheet).map((r) => r.value),
    [undefined, undefined, undefined, undefined, undefined, undefined, undefined, '4'],
  )
})

test('PDF text hits and clipped page rectangles stay page-relative', () => {
  assert.deepEqual(
    positions([{ text: 'No match' }, { text: 'Тест и тест' }, { text: '' }], ' ТЕСТ '),
    [
      { page: 2, start: 0, end: 4 },
      { page: 2, start: 7, end: 11 },
    ],
  )
  const bounds = { left: 10, top: 25, right: 110, bottom: 225, width: 100, height: 200 }

  assert.deepEqual(clip(bounds, { left: 0, top: 125, right: 60, bottom: 250 }), [
    { x: 0, y: 0.5, width: 0.5, height: 0.5 },
  ])
  assert.deepEqual(clip(bounds, { left: 150, top: 120, right: 200, bottom: 140 }), [])
})
