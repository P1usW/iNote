import { i18n } from '@/i18n'
import { onBeforeUnmount } from 'vue'
import { active } from '../profiles/session'
import { invoke } from '@tauri-apps/api/core'
import { report } from '@/ui/feedback'
import { registerToolFlush } from './drafts'

export function words(ru: string, en: string) {
  return i18n.global.locale.value === 'ru' ? ru : en
}

export function auxiliary(id: string, payload: unknown, monitor?: number) {
  return invoke('auxiliary', { profile: active.value, id, payload, monitor })
}

// Coalesce rapid edits, retain failed writes for the next flush.
export function saveQueue<T>(persist: (row: T) => Promise<void>) {
  let pending: T | undefined
  let job: Promise<void> | undefined
  let timer: number | undefined

  async function flush(): Promise<void> {
    clearTimeout(timer)

    if (job) {
      await job

      return flush()
    }

    if (!pending) {
      return
    }

    const value = pending

    job = persist(value)
      .then(() => {
        if (pending === value) {
          pending = undefined
        }
      })
      .finally(() => {
        job = undefined
      })
    await job

    if (pending) {
      await flush()
    }
  }

  function queue(row: T) {
    pending = JSON.parse(JSON.stringify(row))
    clearTimeout(timer)
    timer = window.setTimeout(() => flush().catch(report), 350)
  }

  registerToolFlush(flush)
  onBeforeUnmount(() => clearTimeout(timer))

  return { queue, flush }
}
