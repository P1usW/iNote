import { nextTick, onBeforeUnmount, onMounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { activeDocument } from '@/features/editors/useDocument'
import { flushDraft } from '@/features/tools/drafts'
import { report, run, waitForAction } from './feedback'

export function useDesktopWindow() {
  let unlisten: (() => void) | undefined

  function saveShortcut(event: KeyboardEvent) {
    if (
      (event.ctrlKey || event.metaKey) &&
      (event.code === 'KeyS' || event.key.toLowerCase() === 's')
    ) {
      event.preventDefault()

      return activeDocument.flush().then(flushDraft).catch(report)
    }
  }

  onMounted(async () => {
    window.addEventListener('keydown', saveShortcut, true)

    try {
      unlisten = await getCurrentWindow().onCloseRequested(async (event) => {
        event.preventDefault()

        try {
          await waitForAction()
        } catch {
          return
        }

        await run(async () => {
          await nextTick()
          await activeDocument.flush()
          await flushDraft()
          await getCurrentWindow().destroy()
        })
      })
    } catch (cause) {
      report(cause)
    }
  })

  onBeforeUnmount(() => {
    window.removeEventListener('keydown', saveShortcut, true)
    unlisten?.()
  })
}
