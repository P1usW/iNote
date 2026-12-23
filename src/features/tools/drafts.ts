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

export async function flushDraft() {
  await save?.()
}
