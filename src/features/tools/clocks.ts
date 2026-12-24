import { reactive, ref, watch, computed, onUnmounted } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { api } from '@/api'
import { active, externalGeneration } from '@/features/profiles/session'
import { report } from '@/ui/feedback'
import { counter, elapsed } from './clockModel'

export const clocks = reactive({ countdown: counter(), watch: counter() })
export type Mode = keyof typeof clocks
const initial = () => ({
  id: 'prefs',
  showTimer: true,
  showWatch: true,
  desktopTimer: true,
  desktopWatch: true,
  sound: true,
  volume: 0.45,
})

export const prefs = reactive(initial())
export const duration = ref(300000)
export const laps = ref<number[]>([])
export const done = ref(false)
const now = ref(Date.now())
const running = computed(
  () => clocks.countdown.started !== null || clocks.watch.started !== null,
)

export const remaining = computed(() =>
  Math.max(0, duration.value - elapsed(clocks.countdown, now.value)),
)
export const total = computed(() => elapsed(clocks.watch, now.value))
let audio: AudioContext | undefined

function prepare() {
  try {
    audio ??= new AudioContext()

    return audio.resume().catch(() => {})
  } catch {
    return
  }
}

export async function playMelody() {
  await prepare()
  const ctx = audio

  if (!ctx || !active.value || !prefs.sound) {
    return
  }

  for (const [i, pitch] of [523.25, 659.25, 783.99, 1046.5, 783.99, 1046.5].entries()) {
    const start = ctx.currentTime + i * 0.24
    const osc = ctx.createOscillator()
    const gain = ctx.createGain()

    osc.frequency.value = pitch
    gain.gain.setValueAtTime(0, start)
    gain.gain.linearRampToValueAtTime(0.32 * prefs.volume, start + 0.025)
    gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.72)
    osc.connect(gain).connect(ctx.destination)
    osc.start(start)
    osc.stop(start + 0.73)
  }
}

export function tick() {
  now.value = Date.now()

  if (clocks.countdown.started !== null && !remaining.value) {
    clocks.countdown = { started: null, elapsed: duration.value }
    done.value = true

    if (prefs.sound) {
      playMelody().catch(() => {})
    }
  }
}

export function reset(mode: Mode) {
  clocks[mode] = counter()

  if (mode === 'watch') {
    laps.value = []
  } else {
    done.value = false
  }
}

export function toggle(mode: Mode) {
  const finished = done.value

  tick()

  if (mode === 'countdown' && done.value) {
    // A pause that arrived exactly at the deadline must not repeat the timer.
    if (!finished) {
      return
    }

    reset(mode)
  }

  const clock = clocks[mode]

  if (clock.started === null) {
    clock.started = now.value

    if (mode === 'countdown') {
      return prepare()
    }
  } else {
    clock.elapsed = elapsed(clock, now.value)
    clock.started = null
  }
}

export function lap() {
  tick()
  laps.value.push(total.value)
}

export function useClocks() {
  const interval = useIntervalFn(tick, 30, { immediate: false })

  watch(running, (run) => {
    if (run) {
      interval.resume()
    } else {
      interval.pause()
    }
  })

  function stop() {
    reset('watch')
    reset('countdown')
    duration.value = 300000
    audio?.close().catch(() => {})
    audio = undefined
  }

  onUnmounted(stop)
  let ready = false

  watch(
    [active, externalGeneration],
    async ([profile], old, cleanup) => {
      ready = false

      if (old?.[0] !== profile) {
        stop()
        Object.assign(prefs, initial())
      }

      if (!profile) {
        return
      }

      let stale = false

      cleanup(() => {
        stale = true
      })

      try {
        const [data] = await api<ReturnType<typeof initial>>(profile, {
          op: 'listRecords',
          kind: 'timer_preferences',
        })

        if (!stale) {
          Object.assign(prefs, initial(), data)
          ready = true
        }
      } catch (e) {
        report(e)
      }
    },
    { immediate: true, flush: 'sync' },
  )
  watch(
    prefs,
    () => {
      if (ready && active.value) {
        return api(active.value, {
          op: 'saveRecord',
          kind: 'timer_preferences',
          row: { ...prefs },
        }).catch(report)
      }
    },
    { flush: 'sync' },
  )
}
