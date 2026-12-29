import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  emptyLayout,
  owner,
  placeTab,
  removeTab,
  tidy,
} from '../src/features/workspace/tabModel.ts'

function tab(uid, pinned = false) {
  return { uid, pinned, query: { card: '2' } }
}

test('Moving an open document preserves its single owner and card', () => {
  const desk = emptyLayout()
  const a = tab('a')

  placeTab(desk, a, 0)
  placeTab(desk, tab('b'), 0)
  placeTab(desk, a, 1)
  assert.equal(desk.panes.length, 2)
  assert.equal(desk.panes[0].selected, 'b')
  assert.equal(owner(desk, 'a'), 1)
  assert.equal(desk.focus, 1)
  const copy = globalThis.structuredClone(desk)

  placeTab(copy, a, 0, 0)
  assert.equal(copy.panes.length, 1)
  assert.deepEqual(
    copy.panes[0].tabs.map((t) => t.uid),
    ['a', 'b'],
  )
  assert.equal(copy.panes[0].tabs[0].query.card, '2')
})
test('Pinned tabs remain first and a closed tab activates its neighbour', () => {
  const desk = emptyLayout()

  placeTab(desk, tab('a'), 0)
  placeTab(desk, tab('b', true), 0)
  placeTab(desk, tab('c'), 0, 0)
  assert.deepEqual(
    desk.panes[0].tabs.map((t) => t.uid),
    ['b', 'c', 'a'],
  )
  const closed = removeTab(desk, 'c')

  assert.equal(desk.panes[0].selected, 'a')
  placeTab(desk, closed, 1)
  removeTab(desk, 'b')
  removeTab(desk, 'a')
  assert.equal(desk.focus, 0)
  assert.equal(desk.panes[0].selected, 'c')
  removeTab(desk, 'c')
  tidy(desk)
  assert.deepEqual(desk, emptyLayout())
})
