import { computed, reactive, ref, shallowRef, watch } from 'vue'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { getAllWindows, getCurrentWindow } from '@tauri-apps/api/window'
import { emitTo } from '@tauri-apps/api/event'
import type { LocationQuery, Router } from 'vue-router'
import { api, readDraft, system, type DraftFile } from '@/api'
import { active, applySnapshot } from '../profiles/session'
import {
  currentDocument,
  documents,
  flushLocal,
  useDocument,
} from '../editors/useDocument'
import { documentRoute, homeRoute } from '@/navigation'
import { report } from '@/ui/feedback'
import { folders, loadFolders } from './folders'
import {
  emptyLayout,
  owner,
  placeTab,
  removeTab,
  tidy,
  type Layout,
  type Tab,
} from './tabModel'

export const label = isTauri() ? getCurrentWindow().label : 'main'
export const detached = label.startsWith('document-')
export const layout = reactive(emptyLayout())
export const closed = ref<Tab[]>([])
export const openDocs = shallowRef([...documents.values()])
export const catalog = computed(
  () =>
    new Map(
      folders.value.flatMap((f) =>
        f.documents.map((d) => [d.uid, { ...d, folder: f.path }] as const),
      ),
    ),
)
export const selected = computed(() => layout.panes[layout.focus]?.selected)
const remotes: Record<string, Layout> = {}
let profile = ''
let router: Router
let saving = Promise.resolve()
let updating = false
let ready = false
let focusOwner = 'main'

type Packet = {
  type:
    | 'layout'
    | 'flush'
    | 'open'
    | 'reload'
    | 'return'
    | 'empty'
    | 'focus'
    | 'claim'
    | 'route'
    | 'quick'
    | 'timer'
    | 'refresh'
  path?: string
  desk?: Layout
  tab?: Tab
  uid?: string
  query?: LocationQuery
}
type Message = Packet & { from: string; profile: string; id: string }
const responses = new Map<string, (e?: string, claimed?: boolean) => void>()

export function nativeWindow(
  label: string,
  action: string,
  placement?: unknown,
  background = false,
) {
  return invoke('system_window', { label, action, placement, background })
}

async function request(target: string, packet: Packet) {
  const id = crypto.randomUUID()
  const msg: Message = { ...packet, id, profile, from: label }
  const ack = new Promise<boolean>((resolve, reject) => {
    const timer = setTimeout(() => {
      responses.delete(id)
      reject('windowUnavailable')
    }, 12000)

    responses.set(id, (error, claimed) => {
      clearTimeout(timer)
      responses.delete(id)

      if (error) {
        reject(error)
      } else {
        resolve(!!claimed)
      }
    })
  })

  emitTo(target, 'desk-command', msg).catch((e) => responses.get(id)?.(String(e)))

  return ack
}

export function mainCommand(
  type: 'quick' | 'route' | 'timer' | 'refresh',
  path?: string,
) {
  return request('main', { type, path })
}

async function receive(m: Message) {
  if (
    m.profile !== profile ||
    !profile ||
    (!detached && !remotes[m.from]) ||
    (detached && m.from !== 'main')
  ) {
    throw 'sessionChanged'
  }

  switch (m.type) {
    case 'route':
      if (!detached && m.path) {
        const to = router.resolve(m.path)

        if (to.name === 'settings' || to.params.profile === profile) {
          await router.push(m.path)
          await nativeWindow('main', 'focus')
        }
      }

      break
    case 'refresh':
      await loadFolders()
      break
    case 'quick':
      await nativeWindow('quick', 'create')
      break
    case 'timer': {
      const { clocks, toggle } = await import('../tools/clocks')

      if (clocks.countdown.started === null) {
        await toggle('countdown')
      }

      break
    }

    case 'claim': {
      if (detached || !m.uid || !catalog.value.has(m.uid)) {
        throw 'missingFile'
      }

      if (owner(layout, m.uid) >= 0) {
        await focusTab(m.uid, m.query)
        await nativeWindow('main', 'focus')

        return false
      }

      const other = Object.keys(remotes).find((key) => owner(remotes[key], m.uid!) >= 0)

      if (other && other !== m.from) {
        await request(other, { type: 'open', uid: m.uid, query: m.query })
        await nativeWindow(other, 'focus')

        return false
      }

      const desk = remotes[m.from]

      if (!other) {
        placeTab(desk, { uid: m.uid, pinned: false, query: {} }, desk.focus)
      }

      return true
    }

    case 'flush':
      await flushLocal()
      await persist()
      break
    case 'focus':
      focusOwner = m.from
      await persist()
      break
    case 'layout':
      if (!detached && m.desk) {
        remotes[m.from] = m.desk
        await persist()
      }

      break
    case 'empty':
      delete remotes[m.from]
      await persist()
      break
    case 'open':
      if (!detached && m.uid && !catalog.value.has(m.uid)) {
        await loadFolders()
      }

      await focusTab(m.uid!, m.query)

      if (!detached) {
        await nativeWindow(label, 'focus')
      }

      break
    case 'reload':
      applySnapshot(await api(null, { op: 'bootstrap' }))
      await loadFolders()
      await reconcile(true)
      break
    case 'return':
      if (m.tab) {
        removeTab(remotes[m.from], m.tab.uid)
        placeTab(layout, m.tab, layout.focus)
        await focusTab(m.tab.uid)
        await nativeWindow('main', 'focus')
      }

      break
  }
}

export async function connectWindows(r: Router) {
  router = r

  if (!isTauri()) {
    return
  }

  const win = getCurrentWindow()

  await win.listen<{ id: string; error?: string; claimed?: boolean }>(
    'desk-answer',
    ({ payload }) => responses.get(payload.id)?.(payload.error, payload.claimed),
  )
  await win.listen<Message>('desk-command', async ({ payload: m }) => {
    let error
    let claimed

    try {
      claimed = await receive(m)
    } catch (e) {
      error = String(e)
      report(e)
    }

    await emitTo(m.from, 'desk-answer', { id: m.id, error, claimed })

    if (m.type === 'reload' && detached && !selected.value && !error) {
      await closeChild()
    }
  })
  await win.onFocusChanged(({ payload }) => {
    if (!payload || !ready) {
      return
    }

    if (detached) {
      request('main', { type: 'focus' }).catch(report)
    } else {
      focusOwner = 'main'
      persist().catch(report)
    }
  })

  if (detached) {
    let timer: ReturnType<typeof setTimeout>
    const moved = () => {
      clearTimeout(timer)
      timer = setTimeout(() => position().catch(report), 250)
    }

    await win.onMoved(moved)
    await win.onResized(moved)
  }
}

async function position() {
  const win = getCurrentWindow()

  if (!ready || (await win.isMinimized())) {
    return
  }

  const [size, position, maximized] = await Promise.all([
    win.innerSize(),
    win.outerPosition(),
    win.isMaximized(),
  ])

  layout.placement = {
    size: { width: size.width, height: size.height },
    position: { x: position.x, y: position.y },
    maximized,
  }
}

export function persist() {
  if (!ready || updating || !profile || profile !== active.value) {
    return Promise.resolve()
  }

  const p = profile
  const desk = JSON.parse(JSON.stringify(layout)) as Layout
  const data = JSON.parse(JSON.stringify({ main: desk, remotes, focusOwner }))

  saving = saving
    .catch(() => {})
    .then(async () => {
      if (profile !== p) {
        return
      }

      if (detached) {
        await request('main', { type: 'layout', desk })
      } else {
        await system(p, 'saveLocal', { key: 'layout', data })
      }
    })

  return saving
}

watch(layout, () => persist().catch(report), { deep: true, flush: 'post' })

function valid(input: Layout, seen: Set<string>) {
  if (!input || !Array.isArray(input.panes)) {
    return emptyLayout()
  }

  input.panes = input.panes.slice(0, 2)

  for (const p of input.panes) {
    p.tabs = p.tabs.filter((t) => {
      if (!catalog.value.has(t.uid) || seen.has(t.uid)) {
        return false
      }

      seen.add(t.uid)

      return true
    })
  }

  tidy(input)

  return input
}

export function resetDesk() {
  ready = false
  profile = ''
  focusOwner = 'main'
  closed.value = []

  for (const doc of documents.values()) {
    doc.close()
  }

  documents.clear()
  openDocs.value = []
  currentDocument.value = undefined
  Object.assign(layout, emptyLayout())

  for (const key of Object.keys(remotes)) {
    delete remotes[key]
  }
}

export async function restoreDesk(p: string, background: boolean) {
  if (profile === p) {
    return
  }

  resetDesk()
  const saved = (await system(p, 'localState', { key: 'layout' })) as {
    main: Layout
    remotes: Record<string, Layout>
    focusOwner: string
  } | null

  if (active.value !== p) {
    return
  }

  profile = p
  focusOwner = saved?.focusOwner ?? 'main'
  const seen = new Set<string>()

  if (saved) {
    Object.assign(layout, valid(detached ? saved.remotes[label] : saved.main, seen))

    if (!detached) {
      for (const [key, desk] of Object.entries(saved.remotes)) {
        if (!/^document-[a-f0-9-]{36}$/.test(key)) {
          continue
        }

        const cleaned = valid(desk, seen)

        if (cleaned.panes[0].tabs.length) {
          remotes[key] = cleaned
        }
      }
    }
  }

  ready = true

  if (!detached) {
    for (const [key, desk] of Object.entries(remotes)) {
      try {
        await nativeWindow(
          key,
          'create',
          desk.placement,
          background || saved?.focusOwner !== key,
        )
      } catch (e) {
        delete remotes[key]

        for (const t of desk.panes.flatMap((p) => p.tabs)) {
          placeTab(layout, t, 0)
        }

        report(e)
      }
    }

    await persist()
  }
}

function lookup(id: string) {
  return layout.panes[owner(layout, id)]?.tabs.find((t) => t.uid === id)
}

export function tabRoute(id: string, query?: LocationQuery) {
  const d = catalog.value.get(id)

  return d
    ? { ...documentRoute(d.folder, d.name), query: query ?? lookup(id)?.query }
    : homeRoute()
}

export async function redirectRemote(uid: string, query: LocationQuery) {
  if (detached && owner(layout, uid) < 0) {
    return !(await request('main', { type: 'claim', uid, query }))
  }

  const remote = Object.keys(remotes).find((key) => owner(remotes[key], uid) >= 0)

  if (remote) {
    await request(remote, { type: 'open', uid, query })
    await nativeWindow(remote, 'focus')

    return true
  }

  return false
}

export function focusTab(id: string, query?: LocationQuery) {
  return router.push(tabRoute(id, query))
}

function mount(id: string, file: DraftFile) {
  const d = catalog.value.get(id)

  if (!d || file.uid !== id || documents.has(id)) {
    return
  }

  const doc = useDocument()

  doc.activate({ profile, folder: d.folder, name: d.name }, file)
  doc.query.value = lookup(id)?.query ?? {}
  documents.set(id, doc)
  openDocs.value = [...documents.values()]
}

export async function prepareTab(uid: string) {
  const ids = new Set([uid, ...layout.panes.map((p) => p.selected)])
  const files: DraftFile[] = []

  for (const id of ids) {
    const d = catalog.value.get(id)
    const doc = documents.get(id)

    if (doc && !doc.editor.value) {
      doc.initial.value = doc.draft.value
    }

    if (d && !documents.get(id)?.location.value) {
      const file = await readDraft(profile, d.folder, d.name)

      if (file.uid !== id) {
        throw 'externalConflict'
      }

      files.push(file)
    }
  }

  return files
}

export function activateTab(uid: string, query: LocationQuery, files: DraftFile[]) {
  const tab = lookup(uid)

  if (!tab) {
    placeTab(layout, { uid, query: {}, pinned: false }, layout.focus)
  }

  layout.focus = owner(layout, uid)
  layout.panes[layout.focus].selected = uid
  const record = lookup(uid)!

  record.query = Object.fromEntries(
    Object.entries(query).filter(
      (entry): entry is [string, string] => typeof entry[1] === 'string',
    ),
  )

  for (const file of files) {
    mount(file.uid, file)
  }

  const doc = documents.get(uid)!

  doc.query.value = query
  currentDocument.value = doc
}

function forget(id: string) {
  const tab = removeTab(layout, id)

  documents.get(id)?.close()
  documents.delete(id)
  openDocs.value = [...documents.values()]

  if (tab && catalog.value.has(id)) {
    closed.value.unshift(tab)
    closed.value.length = Math.min(20, closed.value.length)
  }
}

export async function closeTab(id: string) {
  const wasCurrent = selected.value === id

  await documents.get(id)?.flush()
  forget(id)

  if (!selected.value && detached) {
    await closeChild()

    return
  }

  if (wasCurrent) {
    await router.replace(tabRoute(selected.value))
  } else {
    for (const file of await prepareTab(selected.value)) {
      mount(file.uid, file)
    }
  }
}

export async function reopen() {
  const t = closed.value.shift()

  if (!t || !catalog.value.has(t.uid)) {
    return
  }

  await focusTab(t.uid, t.query)
  const opened = lookup(t.uid)

  if (opened) {
    opened.pinned = t.pinned
    tidy(layout)
  }
}

export async function moveTab(tab: Tab, target: number, index?: number) {
  await flushLocal()
  placeTab(layout, tab, target, index)

  for (const file of await prepareTab(tab.uid)) {
    mount(file.uid, file)
  }

  await focusTab(tab.uid)
}

export async function openBeside(id: string, query: LocationQuery = {}) {
  if (owner(layout, id) >= 0) {
    await focusTab(id, query)

    return
  }

  if (await redirectRemote(id, query)) {
    return
  }

  await moveTab(
    { uid: id, pinned: false, query: {} },
    selected.value ? 1 - layout.focus : 0,
  )

  if (Object.keys(query).length) {
    await focusTab(id, query)
  }
}

export async function reconcile(deferClose = false) {
  if (!ready) {
    return
  }

  const old = selected.value

  for (const { uid } of layout.panes.flatMap((p) => [...p.tabs])) {
    const d = catalog.value.get(uid)
    const doc = documents.get(uid)

    if (!d) {
      if (doc && (doc.status.value !== 'saved' || doc.conflict.value)) {
        await doc.checkExternal(true)
      } else {
        forget(uid)
      }
    } else if (doc?.location.value) {
      const loc = doc.location.value

      if (loc.folder !== d.folder || loc.name !== d.name) {
        doc.location.value = { profile, folder: d.folder, name: d.name }
      }

      await doc.checkExternal()
    }
  }

  if (router.currentRoute.value.name === 'document') {
    if (detached && !selected.value) {
      if (!deferClose) {
        await closeChild()
      }

      return
    }

    if (
      !selected.value ||
      old !== selected.value ||
      (catalog.value.has(old) &&
        router.resolve(tabRoute(old)).fullPath !== router.currentRoute.value.fullPath)
    ) {
      await router.replace(tabRoute(selected.value))
    } else {
      for (const file of await prepareTab(selected.value)) {
        mount(file.uid, file)
      }
    }
  }
}

export async function syncDesks() {
  await reconcile()
  await Promise.all(Object.keys(remotes).map((key) => request(key, { type: 'reload' })))
}

export async function flushAll() {
  await flushLocal()
  await Promise.all(Object.keys(remotes).map((key) => request(key, { type: 'flush' })))
  await persist()
}

export async function detach(tab: Tab) {
  await flushLocal()
  const child = 'document-' + crypto.randomUUID()
  const desk = emptyLayout()

  placeTab(desk, tab, 0)
  updating = true
  const previous = JSON.parse(JSON.stringify(layout))

  try {
    if (detached) {
      await request('main', { type: 'return', tab })
    } else {
      remotes[child] = desk
      removeTab(layout, tab.uid)
      updating = false
      await persist()
      await nativeWindow(child, 'create')
    }

    forget(tab.uid)
  } catch (e) {
    delete remotes[child]
    Object.assign(layout, previous)
    throw e
  } finally {
    updating = false
  }

  if (!selected.value && detached) {
    await closeChild()

    return
  }

  await router.replace(tabRoute(selected.value))
  await reconcile()
}

export async function closeChild() {
  if (!ready) {
    return
  }

  await flushLocal()
  await saving
  ready = false

  try {
    await request('main', { type: 'empty' })
  } catch (e) {
    ready = true
    throw e
  }

  await getCurrentWindow().destroy()
}

export async function shutdownDesks() {
  await flushAll()

  if (!isTauri()) {
    return
  }

  if (profile && (await getAllWindows()).some((w) => w.label === 'quick')) {
    await request('quick', { type: 'flush' })
  }

  for (const key of [...Object.keys(remotes), 'quick']) {
    await nativeWindow(key, 'close')
  }

  resetDesk()
}
