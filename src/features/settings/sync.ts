import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { active } from '@/features/profiles/session'
import { i18n } from '@/i18n'

type Action =
  | {
      op:
        | 'info'
        | 'connect'
        | 'check'
        | 'create'
        | 'poll'
        | 'cancel'
        | 'generate'
        | 'disconnect'
    }
  | { op: 'setup'; password: string; recovery: string }
  | { op: 'unlock'; secret: string; recovery: boolean }
  | { op: 'export'; seen: string | null }
  | { op: 'import'; id: string; seen: string; revision: number | null; rename?: string }

export interface Published {
  id: string
  login: string
  version: number
  snapshot: string
  at: number
  behind: number | null
  local: {
    revision: number | null
    base: string | null
    possiblyChanged: boolean
    tracking: boolean
  }
}

interface Account {
  login: string
  slug: string | null
  configured: boolean
  saved: boolean
}

type Remote =
  | { state: 'install' | 'missing' | 'new' | 'locked' }
  | { state: 'ready'; profiles: Published[] }

export const account = ref<Account>()
export const remote = ref<Remote>()
export const syncing = ref(false)
export const issue = ref('')
export const checkedAt = ref<number>()
export const profiles = computed(() =>
  remote.value?.state === 'ready' ? remote.value.profiles : [],
)
export const current = computed(() =>
  profiles.value.find((row) => row.id === active.value),
)
export const availableSnapshots = computed(() => current.value?.behind ?? 0)
let generation = 0

export function syncCommand<T = void>(action: Action) {
  return invoke<T>('github_sync', { action, profile: active.value })
}

export function failure(code: unknown) {
  const key = 'sync.errors.' + String(code)

  return i18n.global.t(i18n.global.te(key) ? key : 'sync.errors.failed')
}

export async function checkVersions() {
  const ticket = ++generation
  const profile = active.value

  syncing.value = true
  issue.value = ''

  try {
    const info = await syncCommand<Account>({ op: 'info' })

    if (ticket !== generation || profile !== active.value) {
      return
    }

    account.value = info
    const result =
      info.configured && info.login
        ? await syncCommand<Remote>({ op: 'check' })
        : undefined

    if (ticket === generation && profile === active.value) {
      remote.value = result
      checkedAt.value = result?.state === 'ready' ? Date.now() : undefined
    }
  } catch (error) {
    if (ticket === generation) {
      remote.value = undefined
      issue.value = String(error)
    }
  } finally {
    if (ticket === generation) {
      syncing.value = false
    }
  }
}

export function useVersionChecks() {
  watch(
    active,
    async (profile) => {
      generation++
      remote.value = undefined
      checkedAt.value = undefined
      issue.value = ''
      syncing.value = false

      if (profile) {
        await checkVersions()
      }
    },
    { immediate: true, flush: 'sync' },
  )
}
