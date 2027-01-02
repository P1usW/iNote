import { ref } from 'vue'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { active } from '../profiles/session'
import { nativeWindow } from '../workspace/tabs'
import { system, type Preferences } from '@/api'
import { report } from '@/ui/feedback'

export const searchOpen = ref(false)
export const inboxRevision = ref(0)
export const trashRevision = ref(0)
export const isMac = /Mac/.test(navigator.platform)
export const shortcut = ref(
  localStorage.getItem('quick-key') ?? (isMac ? 'Super+Alt+N' : 'Control+Alt+N'),
)
export const shortcutError = ref(false)
export const screenKey = ref(
  localStorage.getItem('screen-key') ?? (isMac ? 'Super+Alt+S' : 'Control+Alt+S'),
)
export const initialPreferences = (): Preferences => ({
  days: 30,
  diary: true,
  calendar: true,
  contacts: true,
})
export const preferences = ref(initialPreferences())
export const pendingQuick = ref(false)

export function showSearch() {
  if (active.value) {
    searchOpen.value = true
  }
}

export async function registerKey(key: string, screen = screenKey.value) {
  if (!isTauri()) {
    return
  }

  try {
    await invoke('set_shortcut', { key, screen })
    screenKey.value = screen
    localStorage.setItem('screen-key', screen)
    shortcut.value = key
    shortcutError.value = false
    localStorage.setItem('quick-key', key)
  } catch {
    shortcutError.value = true
    report('shortcutUnavailable')
  }
}

export async function quickNote() {
  if (!active.value) {
    pendingQuick.value = true
    await nativeWindow('main', 'focus')

    return
  }

  pendingQuick.value = false
  await nativeWindow('quick', 'create')
}

export async function savePreferences(next: Preferences) {
  const p = active.value

  if (!p) {
    return
  }

  await system(p, 'saveLocal', { key: 'preferences', data: next })

  if (active.value === p) {
    preferences.value = next
  }
}

let batch: Promise<void> | undefined

export async function index(p: string) {
  if (batch) {
    await batch
  }

  if (active.value !== p) {
    return
  }

  const job = async () => {
    while (active.value === p && (await system(p, 'indexBatch'))) {
      await new Promise((resolve) => setTimeout(resolve, 16))
    }
  }

  batch = job()

  try {
    await batch
  } finally {
    batch = undefined
  }
}
