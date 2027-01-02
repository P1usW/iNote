import test from 'node:test'
import assert from 'node:assert/strict'
import {
  team,
  tournament,
  calculate,
  revise,
  validSetup,
} from '../src/features/tools/tournament.ts'
import {
  original,
  total,
  edit,
  range,
  invalidCues,
  subtitles,
} from '../src/features/tools/audioModel.ts'
import { rectangle, dimensions, drawMark } from '../src/features/tools/screenshot.ts'
import { acceptsAction } from '../src/features/tools/clockModel.ts'

function sample(n, format) {
  const t = tournament('Cup')

  t.format = format
  t.teams = Array.from({ length: n }, (_, i) => team('Team ' + (i + 1)))

  return t
}

test('round robin schedules all unique pairs even with odd numbers', () => {
  for (let n = 2; n < 16; n++) {
    const t = sample(n, 'league')
    const { matches } = calculate(t)
    const pairs = new Set(matches.map((m) => [m.a.id, m.b.id].sort().join('/')))

    assert.equal(matches.length, (n * (n - 1)) / 2)
    assert.equal(pairs.size, matches.length)

    for (const m of matches) {
      t.scores[m.id] = { a: 2, b: 2 }
    }

    for (const r of calculate(t).ranking) {
      assert.equal(r.draws, n - 1)
      assert.equal(r.points, n - 1)
    }
  }
})
test('12 teams, 3 groups, 2 direct places and 2 wildcards, dependent matches invalidated', () => {
  const t = { ...sample(12, 'groups'), groups: 3, qualify: 2, extra: 2 }

  assert.ok(validSetup(t))
  assert.ok(!validSetup({ ...t, extra: 4 }))
  const games = calculate(t).matches

  assert.equal(games.length, 18)

  for (const m of games) {
    const a = t.teams.indexOf(m.a) < t.teams.indexOf(m.b)

    t.scores[m.id] = { a: a ? 3 : 0, b: a ? 0 : 3 }
  }

  const result = calculate(t)

  assert.equal(result.qualified.length, 8)
  assert.equal(new Set(result.qualified).size, 8)
  assert.equal(result.matches.filter((m) => !m.group && m.round === 1).length, 4)

  for (let i = 1; i <= 3; i++) {
    for (const m of calculate(t).matches.filter((m) => !m.group && m.round === i)) {
      assert.ok(m.a && m.b)
      t.scores[m.id] = { a: 1, b: 0 }
    }
  }

  const before = JSON.stringify(t)
  const match = games.find((m) => m.a === t.teams[0] || m.b === t.teams[0])
  const correction = revise(t, match.id, { a: 0, b: 99 })

  assert.ok(correction.lost.length > 0)
  assert.equal(JSON.stringify(t), before)

  for (const m of correction.lost) {
    assert.equal(correction.updated.scores[m.id], undefined)
  }

  for (const m of correction.after.matches.filter((m) => !m.group && m.score)) {
    assert.deepEqual(m.score, t.scores[m.id])
  }
})
test('byes advance once and tied knockout accepts a selected winner', () => {
  const t = sample(5, 'cup')
  const { matches } = calculate(t)

  assert.equal(matches.filter((m) => m.bye).length, 3)
  const game = matches.find((m) => m.a && m.b)
  const { after } = revise(t, game.id, { a: 1, b: 1, winner: game.b.id })

  assert.ok(
    after.matches.some((m) => m.round === 2 && (m.a === game.b || m.b === game.b)),
  )
})
test('cuts, split cues, speed and reorder preserve source timing', () => {
  const a = original({ asset: 'a', length: 10 })
  const b = original({ asset: 'b', length: 4 })
  const p = {
    clips: [a, b],
    marks: [{ at: 11, name: 'B' }],
    cues: [{ from: 2, to: 8, text: 'test' }],
  }
  const next = edit(p, [
    { ...b, speed: 2 },
    ...range(p.clips, 0, 4),
    ...range(p.clips, 6, 10),
  ])

  assert.equal(total(next.clips), 10)
  assert.equal(next.marks[0].at, 0.5)
  assert.deepEqual(
    next.cues.map((c) => [c.from, c.to, c.review]),
    [
      [4, 6, true],
      [6, 8, true],
    ],
  )
  assert.equal(p.cues.length, 1)
  assert.equal(invalidCues(next.cues, 10), false)
  assert.equal(invalidCues([...next.cues, next.cues[0]], 10), true)
  assert.match(subtitles(next.cues, 'srt'), /00:00:04,000 --> 00:00:06,000/)
  assert.match(subtitles(next.cues, 'vtt'), /^WEBVTT\n\n00:00:04\.000/)
  assert.match(subtitles(next.cues, 'md'), /\*\*00:00:04.000\*\* test/)
})
test('redactions replace complete boundary pixels with opaque fills, both sheet axes', () => {
  const a = { x: 17.2, y: 21.3 }
  const b = { x: 5.7, y: 0.8 }
  const r = rectangle(a, b)

  assert.deepEqual(r, { x: 5, y: 0, w: 13, h: 22 })
  assert.deepEqual(dimensions([r, r], true), { width: 26, height: 22 })
  assert.deepEqual(dimensions([r, r], false), { width: 13, height: 44 })
  const calls = []
  const c = {
    save() {},
    restore() {},
    fillRect(...args) {
      calls.push([this.globalAlpha, this.fillStyle, ...args])
    },
  }

  drawMark(c, { kind: 'cover', start: a, end: b, color: 'transparent', size: 4 })
  assert.deepEqual(calls, [[1, '#000000', 5, 0, 13, 22]])
})
test('passive widgets cannot control clocks', () => {
  for (const mode of ['calendar', 'quick', 'worldClock']) {
    const snapshot = { rows: [{ mode }], revision: 5 }
    const accept = (action) => acceptsAction(snapshot, { revision: 5, mode, action })

    assert.ok(accept('open') && accept('hide'))
    assert.ok(!accept('reset') && !accept('pause') && !accept('stop'))
  }
})
