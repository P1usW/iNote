import { useEventListener } from '@vueuse/core'
import type { Ref } from 'vue'
import type { XYPosition } from '@xyflow/vue'

export function useDiagramPan(
  canvas: Ref<HTMLElement | undefined>,
  panBy: (delta: XYPosition) => Promise<boolean>,
) {
  let pointer: (XYPosition & { id: number; onClick?: () => void }) | undefined
  let dragged = false

  useEventListener(
    canvas,
    'pointerdown',
    (event) => {
      dragged = false
      pointer =
        event.button === 2
          ? { id: event.pointerId, x: event.clientX, y: event.clientY }
          : undefined
    },
    { capture: true },
  )

  useEventListener(window, 'pointermove', (event) => {
    if (pointer?.id !== event.pointerId || !(event.buttons & 2)) {
      return
    }

    const x = event.clientX - pointer.x
    const y = event.clientY - pointer.y

    if (!dragged && Math.hypot(x, y) < 4) {
      return
    }

    if (!dragged) {
      canvas.value?.setPointerCapture(event.pointerId)
    }

    dragged = true
    pointer.x = event.clientX
    pointer.y = event.clientY

    return panBy({ x, y })
  })

  useEventListener(window, 'pointerup', (event) => {
    if (pointer?.id !== event.pointerId) {
      return
    }

    if (!dragged) {
      pointer.onClick?.()
    }

    pointer = undefined
  })
  useEventListener(window, ['pointercancel', 'blur'], () => {
    pointer = undefined
  })

  // Some WebViews dispatch contextmenu on press, others on release.
  return function onContextClick(event: MouseEvent, open: () => void) {
    if (pointer && event.button === 2) {
      pointer.onClick = open
    } else if (!dragged || event.button !== 2) {
      open()
    }
  }
}
