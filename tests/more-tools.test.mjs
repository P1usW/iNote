import test from 'node:test'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { parse } from 'vue/compiler-sfc'
import { createServer } from 'vite'
import { fileURLToPath, URL } from 'node:url'
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks'
import assert from 'node:assert/strict'
import { compareText } from '../src/features/tools/diffModel.ts'
import { prettyJson } from '../src/features/tools/jsonModel.ts'
import {
  checkJsonConversion,
  detectFormat,
  detectSeparator,
  parseData,
  tableData,
  toCsv,
  toTable,
  serializeData,
  issue,
} from '../src/features/tools/formatModel.ts'
import { city, localInfo, schedule, working } from '../src/features/tools/worldModel.ts'
import { draw, splitTeams, participants } from '../src/features/tools/randomModel.ts'
import { acceptsAction, rowTime } from '../src/features/tools/clockModel.ts'
import {
  dueReminders,
  reminderTime,
} from '../src/features/tools/calendar/reminderModel.ts'

test('tool and settings templates have valid Vue expressions after formatting', () => {
  for (const area of ['tools', 'settings']) {
    const root = fileURLToPath(new URL('../src/features/' + area, import.meta.url))

    for (const file of readdirSync(root, { recursive: true })) {
      if (file.endsWith('.vue')) {
        const filename = join(root, file)
        const { errors } = parse(readFileSync(filename, 'utf8'), { filename })

        assert.deepEqual(errors, [], filename + ' ' + errors.join(', '))
      }
    }
  }
})

test('reminders are independent and sorted, relative rules move, fixed and snoozed times stay put', () => {
  const start = '2026-02-28T15:15'
  const before = { id: 'a', minutes: 120 }
  const absolute = { id: 'b', at: '2026-02-27T18:00', minutes: 0 }
  const snoozed = { ...absolute, until: Date.parse('2026-02-28T14:00') }
  const moved = '2026-03-01T10:00'

  assert.equal(reminderTime(moved, false, before), Date.parse('2026-03-01T08:00'))
  assert.equal(reminderTime(moved, false, absolute), Date.parse(absolute.at))
  assert.equal(reminderTime(moved, false, snoozed), snoozed.until)
  assert.equal(
    reminderTime(start, true, { minutes: 0, time: '11:05' }),
    Date.parse('2026-02-28T11:05'),
  )
  const events = [
    { id: 'one', start, reminders: [snoozed, before, { ...absolute, done: true }] },
    { id: 'two', start },
  ]

  assert.deepEqual(
    dueReminders(events, Date.parse(start)).map((r) => r.rule.id),
    ['a', 'b'],
  )
  assert.equal(dueReminders(events, snoozed.until - 1).length, 1)
  assert.equal(dueReminders([], Date.now()).length, 0)
})

test('line diff keeps original text, aligned numbers, fragments and navigation', () => {
  const view = compareText('a\nOld value\nb\nc', 'a\nNew value\nb\nc\nd', {})

  assert.equal(view.modified, 1)
  assert.equal(view.added, 1)
  assert.deepEqual(view.hunks, [1, 4])
  assert.equal(view.rows[4].right.number, 5)
  assert.equal(
    view.rows[1].left.pieces
      .filter((p) => p.changed)
      .map((p) => p.value)
      .join(''),
    'Old',
  )
  assert.equal(view.rows[1].right.pieces.map((p) => p.value).join(''), 'New value')
  assert.equal(
    compareText('Hello  world', 'HELLOworld', { spaces: true, fold: true }).hunks.length,
    0,
  )
  assert.equal(compareText('x\n', 'x', {}).removed, 1)
  assert.equal(compareText('', 'x', {}).added, 1)
})
test('JSON diff sorts object keys but preserves array indices and empty values', () => {
  const a = '{"items":[{"price":10},2],"key":{}}'
  const b = '{"key":{},"items":[{"price":10},2]}'

  assert.equal(compareText(a, b, { json: true }).hunks.length, 0)
  const changed = compareText(a, b.replace('10', '12'), { json: true })

  assert.match(
    changed.rows.find((r) => r.changed).right.text,
    /\$\.items\[0\]\.price = 12/,
  )
  assert.equal(compareText('[1,2]', '[2,1]', { json: true }).modified, 2)
  assert.equal(compareText('{}', '[]', { json: true }).modified, 1)
  assert.throws(() => compareText('bad', '{}', { json: true }), SyntaxError)
})

const options = { header: true, delimiter: ';', indent: 2 }

test('JSON formatting and comparison keep large identifiers and duplicate keys visible', () => {
  const a = '{"id":9007199254740992}'
  const b = '{"id":9007199254740993}'

  assert.equal(compareText(a, b, { json: true }).modified, 1)
  assert.equal(compareText('1.0', '1', { json: true }).modified, 0)
  assert.equal(prettyJson(b, false, 4), '{\n    "id": 9007199254740993\n}')
  assert.throws(() => checkJsonConversion(b), /numberPrecision/)
  assert.throws(() => checkJsonConversion('[1e-500]'), /numberPrecision/)
  assert.doesNotThrow(() => checkJsonConversion('{"id":"9007199254740993","v":1.3}'))
  const repeated = '{"k":0,\n"k":1}'

  assert.equal(compareText(repeated, '{"k":1}', { json: true }).removed, 1)
  assert.throws(
    () => checkJsonConversion(repeated),
    (e) => e.message === 'duplicateKey' && e.line === 2,
  )
})

test('CSV import and export use independent separators and headers', () => {
  const source = '"Part, name";price\n"Product, large";50'

  assert.equal(detectFormat(source), 'CSV')
  assert.equal(detectSeparator(source), ';')
  assert.equal(detectSeparator('id\tname\n1\ttest'), '\t')
  const rows = parseData(source, 'CSV', options)
  const data = tableData(rows, false)

  assert.equal(
    toCsv(data, { ...options, header: false, delimiter: ',' }, data.fields),
    '"Product, large",50',
  )
})

test('CSV field selection, quoting, headers and table creation preserve literal strings', () => {
  const sample = [
    { name: 'a;"b"\nc', vendor: { name: 'Acme', phone: '001' } },
    { name: 'd', vendor: { name: 'Next' } },
  ]
  const flat = tableData(sample, true)

  assert.deepEqual(flat.fields, ['name', 'vendor.name', 'vendor.phone'])
  const text = toCsv(flat, options, ['name', 'vendor.phone'])
  const rows = parseData(text, 'CSV', options)

  assert.deepEqual(rows, [
    { name: sample[0].name, 'vendor.phone': '001' },
    { name: 'd', 'vendor.phone': '' },
  ])
  const table = toTable(flat, ['vendor.phone'])

  assert.equal(table.columns[0].kind, 'text')
  assert.equal(table.rows[0].cells.c0, '001')
  assert.equal(
    tableData(sample, false).rows[0].get('vendor'),
    JSON.stringify(sample[0].vendor),
  )
  assert.deepEqual(parseData('1;2\n3;4', 'CSV', { ...options, header: false })[0], {
    1: '1',
    2: '2',
  })
  assert.throws(() => parseData('a;a\n1;2', 'CSV', options), /csvHeaderError/)
  assert.throws(() => parseData('a;b\n1', 'CSV', options), /csvWidth/)
  assert.throws(() => tableData({ 'v.id': 1, v: { id: 2 } }, true), /csvCollision/)
})
test('conversion detects the five formats, rejects invalid mappings and reports syntax location', () => {
  for (const [text, kind] of [
    ['{"a":1}', 'JSON'],
    ['a: 1', 'YAML'],
    ['a = 1', 'TOML'],
    ['<a>1</a>', 'XML'],
    ['a;b\n1;2', 'CSV'],
  ]) {
    assert.equal(detectFormat(text), kind)
    assert.ok(parseData(text, kind, options))
  }

  const sample = { name: 'Alex & Mei', phone: '001' }

  for (const kind of ['JSON', 'YAML', 'TOML']) {
    const formatted = serializeData(sample, kind, 2)

    assert.deepEqual({ ...parseData(formatted, kind, options) }, sample)
  }

  const xml = serializeData({ person: sample }, 'XML', 2)

  assert.deepEqual(parseData(xml, 'XML', options).person, sample)
  assert.throws(() => serializeData({ a: null }, 'TOML', 2), /tomlNull/)
  assert.throws(() => serializeData({ 'bad key': 1 }, 'XML', 2), /xmlKey/)
  assert.throws(() => parseData('<!DOCTYPE a><a/>', 'XML', options), /xmlDtd/)
  const bad = '{\n "a":?\n}'

  assert.throws(
    () => parseData(bad, 'JSON', options),
    (e) => {
      const details = issue(e, bad)

      return details.line === 2 && details.fragment.includes('?')
    },
  )
})

test('world time uses the offset on the requested date and handles DST, midnight and overnight work', () => {
  const berlin = 'Europe/Berlin'
  const tokyo = 'Asia/Tokyo'

  assert.equal(localInfo(tokyo, berlin, Date.parse('2026-01-01T18:00Z')).day, 1)
  assert.equal(localInfo(berlin, tokyo, Date.parse('2026-01-01T18:00Z')).day, -1)
  assert.equal(localInfo(tokyo, berlin, Date.parse('2026-01-01T18:00Z')).offset, '+08:00')
  assert.equal(localInfo(tokyo, berlin, Date.parse('2026-07-01T18:00Z')).offset, '+07:00')
  assert.equal(schedule('2026-03-29', berlin, [city(berlin)]).length, 92)
  assert.equal(schedule('2026-10-25', berlin, [city(berlin)]).length, 100)
  assert.equal(
    schedule('2026-01-01', berlin, [city(berlin), city(tokyo)]).filter((x) => x.all)
      .length,
    4,
  )
  assert.ok(
    working({ ...city('UTC'), from: 1380, to: 60 }, Date.parse('2026-01-01T00:30Z')),
  )
})

test('random draws respect uniqueness, range, counts and team balance', () => {
  const names = Array.from({ length: 13 }, (_, i) => 'A' + i)
  const teams = splitTeams(names, 4, false)

  assert.deepEqual(
    teams.map((g) => g.length),
    [4, 3, 3, 3],
  )
  assert.deepEqual(new Set(teams.flat()), new Set(names))
  assert.deepEqual(
    splitTeams(names, 4, true).map((g) => g.length),
    [4, 4, 4, 1],
  )
  assert.equal(new Set(draw(100, 100)).size, 100)
  assert.deepEqual(draw(1, 3, true), [0, 0, 0])
  assert.throws(() => draw(2, 3))
  assert.deepEqual(participants('A \nB\nA\n\n').duplicates, ['A'])
})
test('desktop commands target only the active recorder revision and pause holds elapsed time', () => {
  const row = { mode: 'recorder', started: 1000, elapsed: 12, done: false, duration: 0 }
  const check = (action, revision = 1) =>
    acceptsAction({ revision: 1, rows: [row] }, { mode: 'recorder', action, revision })

  assert.equal(check('pause'), true)
  assert.equal(check('reset'), false)
  assert.equal(check('stop'), true)
  assert.equal(check('stop', 0), false)
  assert.equal(rowTime(row, 2000), 1012)
  row.started = null
  assert.equal(rowTime(row, 2000), 12)
  assert.equal(check('resume'), true)
  assert.equal(check('pause'), false)
})

test('desktop activity commands respect pause, task availability and stale snapshots', () => {
  const row = { mode: 'tracking', started: 100, elapsed: 0, done: false, duration: 0 }
  const check = (action, revision = 2) =>
    acceptsAction({ revision: 2, rows: [row] }, { mode: 'tracking', action, revision })

  assert.equal(check('task'), false)
  row.task = 'Review'
  assert.equal(check('task'), true)
  assert.equal(check('pause'), true)
  assert.equal(check('stop', 1), false)
  assert.equal(check('reset'), false)
  row.started = null
  row.elapsed = 5000
  assert.equal(rowTime(row, 100000), 5000)
  assert.equal(check('resume'), true)
  assert.equal(check('pause'), false)
  assert.equal(check('stop'), true)
})

async function testServer(ctx) {
  const server = await createServer({
    configFile: false,
    resolve: { alias: { '@': fileURLToPath(new URL('../src', import.meta.url)) } },
    server: { middlewareMode: true, hmr: false, watch: null },
    optimizeDeps: { noDiscovery: true },
  })

  ctx.after(() => server.close())

  return server
}

test('calendar detects disabled notifications and native delivery failures', async (ctx) => {
  const server = await testServer(ctx)
  const { notifyReminder, notificationPermission, notificationsOff } =
    await server.ssrLoadModule('/src/features/tools/calendar/reminders.ts')

  globalThis.window = { Notification: { permission: 'default' } }
  ctx.after(() => {
    clearMocks()
    delete globalThis.window
  })

  let enabled = false
  let sent

  mockIPC(async (command, payload) => {
    if (command === 'notifications_enabled') {
      return enabled
    }

    if (command === 'plugin:notification|is_permission_granted') {
      return true
    }

    if (command === 'plugin:notification|notify') {
      sent = payload.options
      throw Error('unavailable')
    }
  })

  assert.equal(await notificationPermission(), false)
  assert.equal(notificationsOff.value, true)
  enabled = true
  assert.equal(await notificationPermission(), true)
  assert.equal(notificationsOff.value, false)
  const options = {
    title: 'Test',
    actionTypeId: 'reminder',
    extra: { key: 'one', profile: 'demo' },
  }

  await notifyReminder(options)
  assert.deepEqual(sent, options)
  assert.equal(notificationsOff.value, true)
})

test('recorder uses one stream, waits for the last chunk and retains unsaved audio after a failed exit', async (ctx) => {
  const { setInterval, queueMicrotask, Blob, navigator, btoa } = globalThis
  const server = await testServer(ctx)
  const recorder = await server.ssrLoadModule('/src/features/tools/recorder.ts')
  const { session } = await server.ssrLoadModule('/src/features/profiles/session.ts')
  const { prompt } = await server.ssrLoadModule('/src/ui/pageActions.ts')
  const {
    voice,
    connectMicrophone,
    finishRecording,
    toggleRecording,
    pendingClip,
    confirmVoiceExit,
  } = recorder
  let stopped = false
  let fail = true
  let exit = false
  let opened = 0
  const writes = []
  const track = {
    stop() {
      stopped = true
    },
  }

  globalThis.window = { setInterval }
  globalThis.AudioContext = class {
    createAnalyser() {
      return { fftSize: 32, getByteTimeDomainData() {} }
    }
    createMediaStreamSource() {
      return { connect() {} }
    }
    async resume() {}
    async close() {}
  }
  globalThis.MediaRecorder = class {
    static isTypeSupported(type) {
      return type === 'audio/ogg'
    }
    start() {
      this.state = 'recording'
    }
    pause() {
      this.state = 'paused'
    }
    resume() {
      this.state = 'recording'
    }
    stop() {
      this.state = 'inactive'
      queueMicrotask(() => {
        this.ondataavailable({ data: new Blob(['last']) })
        this.onstop()
      })
    }
  }
  Object.defineProperty(navigator, 'mediaDevices', {
    configurable: true,
    value: {
      async enumerateDevices() {
        return []
      },
      async getUserMedia() {
        opened++

        return { getTracks: () => [track], getAudioTracks: () => [track] }
      },
    },
  })
  mockIPC(async (_, payload) => {
    if (payload.request.op === 'listRecords') {
      return []
    }

    if (fail) {
      throw Error('storage')
    }

    writes.push(payload)
  })
  ctx.after(() => {
    session.value.active = null
    clearMocks()
    delete navigator.mediaDevices
    delete globalThis.window
    delete globalThis.AudioContext
    delete globalThis.MediaRecorder
  })
  session.value.active = 'voice-owner'
  recorder.useRecorder()
  await connectMicrophone(true)
  assert.ok(voice.testing)
  await connectMicrophone()
  assert.equal(opened, 1)
  assert.ok(voice.recording)
  toggleRecording()
  assert.equal(voice.started, null)
  toggleRecording()
  assert.ok(voice.started)
  assert.ok(
    confirmVoiceExit(async () => {
      exit = true
    }),
  )
  assert.equal(stopped, false)
  await assert.rejects(prompt.value.submit(''), /storage/)
  assert.ok(stopped)
  assert.ok(pendingClip.value)
  assert.equal(exit, false)
  fail = false
  await Promise.all([prompt.value.submit(''), finishRecording()])
  assert.ok(exit)
  assert.equal(writes.length, 1)
  assert.equal(writes[0].profile, 'voice-owner')
  assert.equal(writes[0].request.row.data, btoa('last'))
  assert.equal(pendingClip.value, undefined)
})

import { totals as reportTotals } from '../src/features/tools/lifeModel.ts'
import { bankAmount, bankDate, nextPayment } from '../src/features/tools/financeModel.ts'

test('transfers conserve cash and never consume budgets, import and schedules retain precision', () => {
  const tx = [
    { date: '2026-03-05', cents: -1000000, account: 'main', to: 'bank' },
    { date: '2026-03-06', category: 'food', cents: -700000 },
    { date: '2026-03-12', category: 'food', cents: -180000 },
  ]

  assert.equal(reportTotals(tx, '2026-03', 2000000).balance, 1120000)
  assert.equal(reportTotals(tx, '2026-03', 0, 'bank').balance, 1000000)
  assert.equal(1200000 - reportTotals(tx, '2026-03', 0).groups.get('food'), 320000)
  assert.equal(bankDate('29.02.2025', 'DD-MM-YYYY'), '')
  assert.equal(bankAmount('-1 234,52', ','), -123452)
  assert.equal(bankAmount('1.2345', ','), null)
  assert.equal(
    nextPayment(nextPayment({ date: '2026-01-31', interval: 'month' })).date,
    '2026-03-31',
  )
})

import { recordKey, mergeStats, practice } from '../src/features/tools/typingModel.ts'

test('code drills keep pair timing and focus on missed characters', () => {
  const metrics = {}

  recordKey(metrics, '=>', 0, '=', 0)
  recordKey(metrics, '=>', 1, '<', 320)
  const stats = mergeStats([{ metrics }, { metrics }])

  assert.equal(stats['=>'].ms, 640)
  assert.equal(stats['>'].errors, 2)
  assert.ok(practice(stats, 'fallback').includes('=>'))
})

import { makeBlocks, arrange, collide } from '../src/features/tools/dashboard.ts'

test('dashboard keeps hidden blocks and restores wide geometry after responsive reflow', () => {
  const blocks = makeBlocks(
    { order: ['diary', 'timer'], enabled: ['diary'], allBoards: true },
    ['one', 'two'],
    true,
  )
  const before = JSON.stringify(blocks)
  const narrow = arrange(blocks, 4).filter((b) => b.visible)

  assert.equal(narrow.length, 4)
  assert.ok(narrow.every((a, i) => narrow.every((b, j) => i === j || !collide(a, b))))
  assert.equal(JSON.stringify(blocks), before)
})
