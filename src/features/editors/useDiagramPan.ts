import { useEventListener } from '@vueuse/core'
import type { Ref } from 'vue'
import type { XYPosition } from '@xyflow/vue'

export function useDiagramPan(
  canvas: Ref<HTMLElement | undefined>,
  panBy: (delta: XYPosition) => Promise<boolean>,
) {
  let pointer: { id: number; x: number; y: number } | undefined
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

  useEventListener(window, ['pointerup', 'pointercancel'], () => {
    pointer = undefined
  })
  useEventListener(window, 'blur', () => {
    pointer = undefined
  })
  useEventListener(
    canvas,
    'contextmenu',
    (event) => {
      if (dragged && event.button === 2) {
        event.preventDefault()
        event.stopPropagation()
        dragged = false
      }
    },
    { capture: true },
  )
}
