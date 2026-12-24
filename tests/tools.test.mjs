import { moveTool, groupIds } from '../src/features/tools/toolLayout.ts'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { parseDate } from '@internationalized/date'
import {
  alphabet,
  units,
  password,
  convert,
  qrContent,
} from '../src/features/tools/universal.ts'
import { matchText, codec, generate, jwt, csv } from '../src/features/tools/devModel.ts'
import { jsonData, prettyJson } from '../src/features/tools/jsonModel.ts'
import { parseFormula } from '../src/features/tools/plotModel.ts'
import {
  birthdays,
  newContact,
  review,
  cents,
  totals,
} from '../src/features/tools/lifeModel.ts'
import {
  acceptsAction,
  counter,
  desktopRows,
  elapsed,
  displayTime,
  rowTime,
} from '../src/features/tools/clockModel.ts'

test('all unit pairs round-trip, SI and IEC prefixes differ', () => {
  for (const [kind, factors] of Object.entries(units)) {
    for (const from of Object.keys(factors)) {
      for (const to of Object.keys(factors)) {
        const value = convert('310,45', kind, from, to)

        assert.ok(Math.abs(Number(convert(value, kind, to, from)) - 310.45) < 1e-8)
      }
    }
  }

  assert.equal(convert('32', 'temperature', '°F', '°C'), '0')
  assert.equal(convert('-1', 'temperature', 'K', '°C'), '')
  assert.equal(convert('1', 'information', 'KiB', 'B'), '1024')
  assert.equal(convert('1', 'information', 'kB', 'B'), '1000')
})
test('password constraints and impossible choices', () => {
  const all = Object.values(alphabet)

  for (const n of [4, 20, 256]) {
    const result = password(n, all, 'l0O')

    assert.equal(result.length, n)
    assert.ok(all.every((set) => [...result].some((c) => set.includes(c))))
    assert.doesNotMatch(result, /[l0O]/)
  }

  assert.throws(() => password(6, [], ''))
  assert.throws(() => password(6, ['ab'], 'ab'))
})
test('QR encodes structured text without injecting extra fields', () => {
  assert.equal(
    qrContent('wifi', { main: 'x;y', security: 'WPA', password: 'a:b' }),
    'WIFI:T:WPA;S:x\\;y;P:a\\:b;;',
  )
  assert.match(
    qrContent('credential', { main: 'Иван', phone: '+1', email: '' }),
    /FN:Иван\r\n/,
  )
  assert.throws(() => qrContent('url', { main: 'javascript:1' }))
})
test('clock includes suspended time and excludes pauses', () => {
  assert.equal(elapsed({ elapsed: 100, started: 5 }, 60005), 60100)
  assert.equal(elapsed({ elapsed: 100, started: null }, 60005), 100)
  assert.equal(displayTime(3599999), '01:00:00')
  assert.equal(displayTime(3599999, true), '00:59:59.99')
  assert.equal(displayTime(-500), '00:00:00')
})
test('desktop clocks default on for older profiles and ignore internal mini widget settings', () => {
  const clocks = { countdown: counter(), watch: counter() }
  const prefs = { showTimer: false, showWatch: false }
  const rows = () => desktopRows(clocks, prefs, 10000, false)

  assert.deepEqual(rows(), [])
  clocks.countdown.started = 100
  clocks.watch.elapsed = 5000
  assert.deepEqual(
    rows().map((row) => row.mode),
    ['countdown', 'watch'],
  )
  assert.equal(rowTime(rows()[0], 5100), 5000)
  assert.equal(rowTime(rows()[0], 90100), 0)
  assert.equal(rowTime(rows()[1], 90100), 5000)
  prefs.desktopTimer = false
  assert.deepEqual(
    rows().map((row) => row.mode),
    ['watch'],
  )
  prefs.desktopWatch = false
  assert.deepEqual(rows(), [])
  prefs.desktopTimer = true
  assert.deepEqual(
    rows().map((row) => row.mode),
    ['countdown'],
  )
})

test('widget commands only affect the displayed clock in the current revision', () => {
  const clocks = { countdown: { started: 100, elapsed: 0 }, watch: counter() }
  const snapshot = { revision: 3, rows: desktopRows(clocks, {}, 2000, false) }
  const command = { revision: 3, mode: 'countdown', action: 'pause' }

  assert.equal(acceptsAction(snapshot, command), true)
  assert.equal(acceptsAction(null, command), false)
  assert.equal(acceptsAction(snapshot, { ...command, revision: 1 }), false)
  assert.equal(acceptsAction(snapshot, { ...command, mode: 'watch' }), false)
  assert.equal(acceptsAction(snapshot, { ...command, action: 'resume' }), false)
  clocks.countdown = { started: null, elapsed: 2000 }
  snapshot.rows = desktopRows(clocks, {}, 2000, true)
  assert.equal(acceptsAction(snapshot, command), false)
  assert.equal(acceptsAction(snapshot, { ...command, action: 'expire' }), false)
  assert.equal(acceptsAction(snapshot, { ...command, action: 'repeat' }), true)
  assert.equal(acceptsAction(snapshot, { ...command, action: 'reset' }), true)
})

test('encodings keep UTF-8 data and reject invalid bytes', () => {
  for (const t of ['HEX', 'URL', 'Base64', 'Base64URL', 'Unicode']) {
    const s = '🌿 Привет & café'

    assert.equal(codec(codec(s, t, false), t, true), s)
  }

  assert.throws(() => codec('zz', 'HEX', true))
  assert.throws(() => codec('/w==', 'Base64', true))
  const token =
    ['{"alg":"none"}', '{"exp":123}'].map((s) => codec(s, 'Base64URL', false)).join('.') +
    '.'

  assert.equal(jwt(token).payload.exp, 123)
  assert.throws(() => jwt('abc'))
})
test('regex groups, replacement and zero length matches', () => {
  const m = matchText('(\\d+)', 'g', '1 22', '<$1>')

  assert.equal(m.result, '<1> <22>')
  assert.deepEqual(m.found[1].groups, ['22'])
  assert.equal(matchText('^', 'g', 'abc', 'x').found.length, 1)
  assert.throws(() => matchText('(', 'g', '', ''))
})
test('generator uses requested field types and CSV quoting', () => {
  const fields = ['UUID', 'number', 'boolean', 'choice'].map((type) => ({
    type,
    name: type,
    options: 'one,two',
  }))
  const rows = JSON.parse(generate(fields, 10, 'en', 'JSON'))

  assert.equal(rows.length, 10)
  assert.equal(typeof rows[0].number, 'number')
  assert.equal(typeof rows[0].boolean, 'boolean')
  assert.throws(() => generate(fields, 10001, 'ru', 'JSON'))
  assert.equal(csv([['a"b', 23]]), '"a""b","23"')
})
test('JSON keeps numeric tokens and paths, reports error locations', () => {
  const s = '{"a b":[9007199254740993,"a, b{}"]}'

  assert.equal(prettyJson(prettyJson(s), true), s)
  assert.equal(jsonData(s).root.children[0].children[1].path, '$["a b"][1]')
  assert.equal(jsonData('{\n "x": }').line, 2)
  assert.ok(jsonData('{"x":true,}').error)
})
test('plot grammar has precedence, degrees and bounded scope', () => {
  assert.equal(parseFormula('y=-x^2+2^3^2')(2), 508)
  assert.equal(parseFormula('sin(x)', true)(90), 1)
  assert.ok(Number.isNaN(parseFormula('sqrt(x)')(-3)))
  assert.throws(() => parseFormula('globalThis.alert(1)'))
  assert.throws(() => parseFormula('x+'))
})
test('birthdays recur on leap day or February 28 and link to contact', () => {
  const contact = { ...newContact(), name: 'Иван', birthday: '2000-02-29' }
  const result = birthdays(
    [contact],
    ['2024-02-28', '2024-02-29', '2025-02-28'].map(parseDate),
    'День рождения',
  )

  assert.deepEqual(
    result.map((e) => e.start),
    ['2024-02-29T00:00', '2025-02-28T00:00'],
  )
  assert.equal(result[0].id, 'birthday-' + contact.id)
  assert.equal(result[0].end, '2024-03-01T00:00')
})
test('finance sums use integer cents, periods and opening balances', () => {
  assert.equal(cents('1,5'), 150)
  assert.equal(cents('100.001'), null)
  const data = totals(
    [
      { date: '2026-01-31', cents: 1000 },
      { date: '2026-02-01', category: 'food', cents: -50 },
      { date: '2026-02-28', cents: 30 },
    ],
    '2026-02',
    100,
  )

  assert.equal(data.balance, 1080)
  assert.equal(data.income, 30)
  assert.equal(data.groups.get('food'), 50)
})
test('practice requeues forgotten words and drops known ones', () => {
  assert.deepEqual(review(['a', 'b'], true), ['b', 'a'])
  assert.deepEqual(review(['a'], false), [])
  assert.deepEqual(review([], true), [])
})

test('tool order preserves hidden slots and limits moves to the home group and favorites', () => {
  const tools = ['timer', 'converter', 'qr', 'today'].map((id) => ({
    id,
    category: id === 'today' ? 'life' : 'general',
  }))
  const initial = { toolOrder: ['timer', 'converter', 'qr'], favoriteTools: [] }
  const pin = moveTool(initial, tools, tools[1])

  assert.deepEqual(groupIds(pin, tools, 'general'), ['timer', 'qr'])
  const sorted = moveTool(pin, tools, tools[2], { group: 'general', index: 0 })

  assert.deepEqual(moveTool(sorted, tools, tools[1]).toolOrder, [
    'qr',
    'converter',
    'timer',
    'today',
  ])
  assert.equal(moveTool(pin, tools, tools[1], { group: 'life', index: 0 }), pin)
  const both = moveTool(pin, tools, tools[3], { group: 'favorites', index: 0 })

  assert.deepEqual(both.favoriteTools, ['today', 'converter'])
  const reverse = moveTool(both, tools, tools[1], { group: 'favorites', index: 0 })

  assert.deepEqual(reverse.favoriteTools, ['converter', 'today'])
  const restored = moveTool(reverse, tools, tools[1], { group: 'general', index: 2 })

  assert.deepEqual(groupIds(restored, tools, 'general'), ['timer', 'qr', 'converter'])
  assert.deepEqual(restored.favoriteTools, ['today'])
  assert.deepEqual(groupIds(restored, tools, 'life'), [])
  assert.deepEqual(initial.favoriteTools, [])
})
