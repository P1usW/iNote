import { onBeforeUnmount, ref, shallowRef } from 'vue'
import { useEventListener } from '@vueuse/core'

// Keep the document order intact during the gesture. Only the preview moves.
export function useColumnDrag(reorder: (id: string, index: number) => void) {
  const list = ref<HTMLOListElement>()
  const drag = shallowRef<{
    id: string
    pointer: number
    from: number
    rows: DOMRect[]
    startY: number
    scroller: HTMLElement
    startScroll: number
  }>()
  const offset = ref(0)
  const destination = ref(0)
  let pointerY = 0
  let frame = 0

  function preview() {
    const active = drag.value

    if (!active) {
      return
    }

    const { rows, from, scroller } = active
    const original = rows[from]
    const dy = pointerY - active.startY + scroller.scrollTop - active.startScroll

    offset.value = Math.max(
      rows[0].top - original.top,
      Math.min(dy, rows[rows.length - 1].bottom - original.bottom),
    )

    let to = from

    if (offset.value > 0) {
      while (
        to + 1 < rows.length &&
        original.bottom + offset.value >= rows[to + 1].top + rows[to + 1].height / 2
      ) {
        to++
      }
    } else {
      while (
        to > 0 &&
        original.top + offset.value <= rows[to - 1].top + rows[to - 1].height / 2
      ) {
        to--
      }
    }

    destination.value = to
  }

  function tick() {
    const active = drag.value

    if (!active) {
      return
    }

    const { scroller, startY } = active

    if (pointerY !== startY && scroller.scrollHeight > scroller.clientHeight) {
      const rect = scroller.getBoundingClientRect()
      const edge = 36
      const speed =
        Math.max(0, pointerY - rect.bottom + edge) -
        Math.max(0, rect.top + edge - pointerY)

      scroller.scrollTop += Math.max(-12, Math.min(12, speed / 3))
    }

    preview()
    frame = requestAnimationFrame(tick)
  }

  function start(event: PointerEvent, id: string, index: number) {
    const element = list.value
    const scroller = element?.closest<HTMLElement>('.board-list-page')

    if (
      drag.value ||
      !event.isPrimary ||
      event.button !== 0 ||
      !element ||
      !scroller ||
      element.children.length < 2
    ) {
      return
    }

    pointerY = event.clientY
    destination.value = index
    offset.value = 0
    drag.value = {
      id,
      pointer: event.pointerId,
      from: index,
      rows: Array.from(element.children, (row) => row.getBoundingClientRect()),
      startY: pointerY,
      scroller,
      startScroll: scroller.scrollTop,
    }
    element.setPointerCapture(event.pointerId)
    frame = requestAnimationFrame(tick)
  }

  function move(event: PointerEvent) {
    if (drag.value?.pointer === event.pointerId) {
      pointerY = event.clientY
      preview()
    }
  }

  function cancel() {
    cancelAnimationFrame(frame)
    const active = drag.value

    drag.value = undefined

    if (active && list.value?.hasPointerCapture(active.pointer)) {
      list.value.releasePointerCapture(active.pointer)
    }
  }

  function finish(event: PointerEvent) {
    const active = drag.value

    if (active?.pointer === event.pointerId) {
      move(event)
      cancel()
      reorder(active.id, destination.value)
    }
  }

  function interrupted(event: PointerEvent) {
    if (event.pointerId === drag.value?.pointer) {
      cancel()
    }
  }

  function rowStyle(index: number) {
    const active = drag.value

    if (!active) {
      return
    }

    const { from, rows } = active
    const to = destination.value
    let shift = 0

    if (index === from) {
      shift = offset.value
    } else if (index > from && index <= to) {
      shift = -rows[from].height
    } else if (index < from && index >= to) {
      shift = rows[from].height
    }

    return { transform: 'translateY(' + shift + 'px)' }
  }

  useEventListener(window, 'keydown', (event) => {
    if (event.key === 'Escape' && drag.value) {
      cancel()
    }
  })
  useEventListener(window, 'blur', cancel)
  useEventListener(window, 'resize', cancel)
  onBeforeUnmount(cancel)

  return { list, drag, start, move, finish, interrupted, rowStyle }
}
