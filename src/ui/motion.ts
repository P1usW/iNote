import { computed, nextTick, watch, type ObjectDirective } from 'vue'
import { usePreferredReducedMotion } from '@vueuse/core'
import { session } from '@/features/profiles/session'

const preference = usePreferredReducedMotion()

export const motion = computed(
  () => session.value.settings.uiAnimations && preference.value !== 'reduce',
)
const running = new Set<Animation>()
let wave: ViewTransition | undefined

export function useMotion() {
  watch(
    motion,
    (enabled) => {
      document.documentElement.dataset.motion = enabled ? 'on' : 'off'

      if (!enabled) {
        wave?.skipTransition()

        for (const animation of running) {
          animation.cancel()
        }
      }
    },
    { immediate: true, flush: 'sync' },
  )
}

export function animate(element: Element, frames: Keyframe[], duration = 180) {
  if (!motion.value || !element.animate) {
    return Promise.resolve()
  }

  const animation = element.animate(frames, {
    duration,
    easing: 'cubic-bezier(.2,.7,.25,1)',
  })

  running.add(animation)
  const done = () => {
    running.delete(animation)
  }

  return animation.finished.then(done, done)
}

export const vTabMotion: ObjectDirective<HTMLElement> = {
  updated(el, { value, oldValue }) {
    if (value !== oldValue) {
      animate(el, [{ opacity: 0 }, { opacity: 1 }], 150).catch(console.warn)
    }
  },
}

export async function revealTheme(origin: DOMRect | undefined, apply: () => void) {
  const root = document.documentElement

  if (!motion.value || !origin) {
    apply()

    return
  }

  if (!document.startViewTransition) {
    apply()
    await nextTick()
    const app = document.querySelector('.application')

    if (app) {
      animate(app, [{ opacity: 0.65 }, { opacity: 1 }]).catch(console.warn)
    }

    return
  }

  wave?.skipTransition()
  const x = origin.left + origin.width / 2
  const y = origin.top + origin.height / 2
  const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y))

  root.style.setProperty('--theme-origin', x + 'px ' + y + 'px')
  root.style.setProperty('--theme-radius', Math.ceil(radius) + 'px')

  const current = document.startViewTransition(async () => {
    root.dataset.themeChange = ''
    apply()
    await nextTick()
  })

  wave = current
  const captured = () => {
    if (wave === current) {
      delete root.dataset.themeChange
    }
  }

  current.ready.then(captured, captured).catch(console.warn)
  current.finished
    .then(() => {
      if (wave === current) {
        delete root.dataset.themeChange
        wave = undefined
      }
    })
    .catch(console.warn)
  await current.updateCallbackDone
}

// Remove leaving items from the grid without losing their size or their old position.
export function leaveGrid(el: Element) {
  if (!motion.value || !(el instanceof HTMLElement)) {
    return
  }

  const { offsetLeft, offsetTop, offsetWidth, offsetHeight } = el

  Object.assign(el.style, {
    left: offsetLeft + 'px',
    top: offsetTop + 'px',
    width: offsetWidth + 'px',
    height: offsetHeight + 'px',
    position: 'absolute',
    pointerEvents: 'none',
  })
  el.inert = true
}

const pending = new WeakMap<HTMLDetailsElement, { open: boolean }>()

export async function toggleDetails(event: MouseEvent) {
  const element = event.currentTarget as HTMLDetailsElement
  const summary = element.querySelector('summary')

  if (
    !motion.value ||
    !summary ||
    !(event.target instanceof Node) ||
    !summary.contains(event.target)
  ) {
    return
  }

  event.preventDefault()
  const previous = pending.get(element)
  const state = { open: !(previous?.open ?? element.open) }

  pending.set(element, state)
  const panel = summary.nextElementSibling
  const floating = panel && getComputedStyle(panel).position === 'absolute'
  const start = element.getBoundingClientRect().height

  if (previous) {
    for (const animation of (floating ? panel : element).getAnimations()) {
      animation.cancel()
    }
  }

  element.open = true

  if (floating) {
    const frames = [
      { opacity: 0, translate: '0 -4px' },
      { opacity: 1, translate: '0 0' },
    ]

    await animate(panel, state.open ? frames : frames.reverse(), 150)
  } else {
    const expanded = element.getBoundingClientRect().height

    element.open = false
    const collapsed = element.getBoundingClientRect().height

    element.open = true
    element.style.overflow = 'clip'
    await animate(element, [
      { height: start + 'px' },
      { height: (state.open ? expanded : collapsed) + 'px' },
    ])
  }

  if (pending.get(element) === state) {
    element.open = state.open
    element.style.removeProperty('overflow')
    pending.delete(element)
  }
}
