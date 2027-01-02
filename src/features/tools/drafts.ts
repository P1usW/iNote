import { onBeforeUnmount } from 'vue'

let save: (() => Promise<void>) | undefined

export let diaryDraft: (() => { text: string; id: string; dirty: boolean }) | undefined
export function registerDraft(
  flush: () => Promise<void>,
  read: NonNullable<typeof diaryDraft>,
) {
  diaryDraft = read
  save = flush
  onBeforeUnmount(() => {
    if (save === flush) {
      save = undefined
      diaryDraft = undefined
    }
  })
}

const toolFlushes = new Set<() => Promise<void>>()

export function registerToolFlush(flush: () => Promise<void>) {
  toolFlushes.add(flush)
  onBeforeUnmount(() => toolFlushes.delete(flush))
}

export async function flushDraft() {
  for (const flush of toolFlushes) {
    await flush()
  }

  await save?.()
}
