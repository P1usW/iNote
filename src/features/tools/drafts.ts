import { onBeforeUnmount } from 'vue'

let save: (() => Promise<void>) | undefined

export function registerDraft(flush: () => Promise<void>) {
  save = flush
  onBeforeUnmount(() => {
    if (save === flush) {
      save = undefined
    }
  })
}

export async function flushDraft() {
  await save?.()
}
