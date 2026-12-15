import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  breadcrumbs,
  compareItems,
  inBranch,
  indexFolders,
  joinFolder,
  leafOf,
  parentOf,
  visibleFolders,
} from '../src/features/workspace/folderModel.ts'

function folder(path, createdAt = 0, pinned = false) {
  return {
    path,
    name: leafOf(path),
    pinned,
    createdAt,
    documents: [],
    preferences: { view: 'table', sort: 'date' },
  }
}

test('paths distinguish same names in different branches and exact segment boundaries', () => {
  const branch = 'Работа #1/50%'

  assert.equal(parentOf('Работа #1'), '')
  assert.equal(parentOf(branch), 'Работа #1')
  assert.equal(joinFolder('', 'A'), 'A')
  assert.equal(joinFolder(branch, 'A'), 'Работа #1/50%/A')
  assert.equal(inBranch(branch, branch), true)
  assert.equal(inBranch(branch + '/C', branch), true)
  assert.equal(inBranch(branch + '2/C', branch), false)
  assert.deepEqual(breadcrumbs(branch), [
    { name: 'Работа #1', path: 'Работа #1' },
    { name: '50%', path: branch },
  ])
})

test('the tree expands one level at a time and respects sibling pins and per-folder sort', () => {
  const root = folder('A', 1, true)

  root.preferences.sort = 'name'

  const { byPath, children } = indexFolders(
    [
      folder('B/C'),
      folder('B', 8),
      folder('A/Z', 0, true),
      folder('A/C/1'),
      folder('A/C'),
      folder('A/D', 1),
      root,
    ],
    'en',
  )
  const paths = (open) =>
    visibleFolders(children, new Set(open)).map(({ folder }) => folder.path)

  assert.deepEqual(paths([]), ['A', 'B'])
  assert.deepEqual(paths(['A']), ['A', 'A/Z', 'A/C', 'A/D', 'B'])
  assert.deepEqual(paths(['A', 'A/C', 'B']), [
    'A',
    'A/Z',
    'A/C',
    'A/C/1',
    'A/D',
    'B',
    'B/C',
  ])
  assert.notEqual(byPath.get('A/C'), byPath.get('B/C'))
})

test('sort uses natural names, creation time, and places missing dates last', () => {
  const { collator } = indexFolders([], 'ru')
  const docs = [
    { name: 'заметка 10.md', createdAt: 12 },
    { name: 'Заметка 2.md', createdAt: 10 },
    { name: 'А.md', createdAt: null },
    { name: 'Б.md', createdAt: 10 },
  ]
  const sorted = (sort) =>
    [...docs].sort(compareItems(sort, collator)).map((doc) => doc.name)

  assert.deepEqual(sorted('name'), ['А.md', 'Б.md', 'Заметка 2.md', 'заметка 10.md'])
  assert.deepEqual(sorted('date'), ['заметка 10.md', 'Б.md', 'Заметка 2.md', 'А.md'])
})
