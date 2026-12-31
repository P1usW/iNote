import { detached, shutdownDesks, closeChild } from '@/features/workspace/tabs'
import { nextTick, onBeforeUnmount, onMounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { activeDocument } from '@/features/editors/useDocument'
import { flushDraft } from '@/features/tools/drafts'
import { confirmVoiceExit } from '@/features/tools/recorder'
import { report, run, waitForAction } from './feedback'

export function useDesktopWindow() {
  let unlisten: (() => void) | undefined

  function saveShortcut(event: KeyboardEvent) {
    if (event.target instanceof Element && event.target.closest('[data-recording]')) {
      return
    }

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

        const close = async () => {
          await nextTick()
          await flushDraft()

          if (detached) {
            await closeChild()

            return
          }

          await shutdownDesks()
          await getCurrentWindow().destroy()
        }

        if (detached || !confirmVoiceExit(close)) {
          await run(close)
        }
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
