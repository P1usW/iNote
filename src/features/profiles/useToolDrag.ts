import { nextTick, onBeforeUnmount, ref, shallowRef, type Ref } from 'vue'
import { useEventListener } from '@vueuse/core'
import type { tools } from '@/features/tools/registry'
import type { Group, Placement } from '@/features/tools/toolLayout'

type Tool = (typeof tools)[number]
type Grab = {
  tool: Tool
  group: Group
  pointer: number
  x: number
  y: number
  rect: DOMRect
}

export function useToolDrag(
  page: Ref<HTMLElement | undefined>,
  commit: (tool: Tool, target: Placement) => Promise<void>,
) {
  const drag = shallowRef<Grab>()
  const target = shallowRef<Placement>()
  const ghost = ref<HTMLElement>()
  let grab: Grab | undefined
  let x = 0
  let y = 0
  let frame = 0
  let dropping = false

  function start(e: PointerEvent, tool: Tool, group: Group) {
    if (
      grab ||
      dropping ||
      !e.isPrimary ||
      e.button !== 0 ||
      (e.target as Element).closest('.tool-star')
    ) {
      return
    }

    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()

    grab = { tool, group, pointer: e.pointerId, x: e.clientX, y: e.clientY, rect }
  }

  function locate() {
    const el = page.value
    const active = drag.value

    if (!active || !el) {
      return
    }

    const section = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-group]')
    const group = section?.dataset.group as Group | undefined

    if (
      !section ||
      !el.contains(section) ||
      !group ||
      (group !== 'favorites' && group !== active.tool.category)
    ) {
      target.value = undefined

      return
    }

    const grid = section.querySelector<HTMLElement>('.tool-grid')!
    const area = grid.getBoundingClientRect()
    const slots = Array.from(
      grid.querySelectorAll<HTMLElement>('.tool-slot:not([inert])'),
    )
    let distance = Infinity
    let index = 0

    for (const [i, slot] of slots.entries()) {
      // Layout positions stay stable while the children animate between slots.
      const dx = x - area.left - slot.offsetLeft - slot.offsetWidth / 2
      const dy = y - area.top - slot.offsetTop - slot.offsetHeight / 2
      const d = dx * dx + dy * dy

      if (d < distance) {
        distance = d
        index = i
      }
    }

    if (group !== active.group && slots.length && target.value?.group !== group) {
      const last = slots[slots.length - 1]

      if (
        y > area.top + last.offsetTop + last.offsetHeight ||
        (index === slots.length - 1 &&
          x > area.left + last.offsetLeft + last.offsetWidth / 2)
      ) {
        index = slots.length
      }
    }

    if (target.value?.group !== group || target.value.index !== index) {
      target.value = { group, index }
    }
  }

  function tick() {
    const el = page.value
    const active = drag.value

    if (!el || !active || dropping) {
      return
    }

    if (ghost.value) {
      ghost.value.style.transform =
        'translate3d(' + (x - active.x) + 'px,' + (y - active.y) + 'px,0)'
    }

    const rect = el.getBoundingClientRect()
    const speed = Math.max(0, y - rect.bottom + 40) - Math.max(0, rect.top + 40 - y)

    el.scrollTop += Math.max(-14, Math.min(14, speed / 3))
    locate()
    frame = requestAnimationFrame(tick)
  }

  function move(e: PointerEvent) {
    if (!grab || e.pointerId !== grab.pointer || dropping) {
      return
    }

    x = e.clientX
    y = e.clientY

    if (!drag.value && Math.hypot(x - grab.x, y - grab.y) > 6) {
      drag.value = grab
      page.value?.setPointerCapture(e.pointerId)
      nextTick(tick).catch(console.warn)
    }
  }

  function cancel() {
    if (dropping) {
      return
    }

    cancelAnimationFrame(frame)
    const previous = grab

    grab = undefined
    drag.value = undefined
    target.value = undefined

    if (previous && page.value?.hasPointerCapture(previous.pointer)) {
      page.value.releasePointerCapture(previous.pointer)
    }
  }

  async function end(e: PointerEvent) {
    if (!grab || grab.pointer !== e.pointerId || dropping) {
      return
    }

    if (!drag.value) {
      cancel()

      return
    }

    x = e.clientX
    y = e.clientY
    locate()
    const to = target.value

    if (!to) {
      cancel()

      return
    }

    dropping = true
    cancelAnimationFrame(frame)

    try {
      await commit(grab.tool, to)
    } finally {
      dropping = false
      cancel()
    }
  }

  useEventListener(window, 'pointermove', move)
  useEventListener(window, 'pointerup', end)
  useEventListener(window, 'pointercancel', cancel)
  useEventListener(window, 'blur', cancel)
  useEventListener(window, 'keydown', (e) => {
    if (e.key === 'Escape') {
      cancel()
    }
  })
  onBeforeUnmount(cancel)

  return { drag, target, ghost, start, cancel }
}
