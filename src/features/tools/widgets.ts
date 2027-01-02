import { ref, reactive, watch, computed } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { useRoute } from 'vue-router'
import { active, externalGeneration } from '../profiles/session'
import { api, compareRecord, system } from '@/api'
import { prefs, clocks, duration, done } from './clocks'
import {
  trackPrefs,
  setTrackingPref,
  currentActivity,
  activityName,
  activeTask,
} from './tracking'
import { recorderPrefs, changePref, voice, pendingClip } from './recorder'
import { stamp } from './activityModel'
import type { DesktopRow } from './clockModel'
import { report } from '@/ui/feedback'
import { saveQueue, words } from './newTools'
import { i18n } from '@/i18n'
import { validZone, type WorldPrefs } from './worldModel'

export const modes = [
  'countdown',
  'watch',
  'tracking',
  'recorder',
  'worldClock',
  'calendar',
  'quick',
] as const
export type Mode = (typeof modes)[number]
export function title(id: Mode) {
  const t = i18n.global.t

  return id === 'calendar'
    ? t('calendar.title')
    : id === 'quick'
      ? words('Быстрая заметка', 'Quick note')
      : t('kit.' + (id === 'tracking' ? 'timeTracking' : id))
}

function initial(id: Mode) {
  return {
    id,
    inside: false,
    desktop: false,
    always: false,
    compact: false,
    top: true,
    locked: false,
    opacity: 100,
    width: 312,
    bg: '',
    fg: '',
    zones: [] as string[],
  }
}

export type Style = ReturnType<typeof initial>

function defaults() {
  return Object.fromEntries(modes.map((m) => [m, initial(m)])) as Record<Mode, Style>
}

export const appearances = reactive(defaults())
export const hidden = ref(false)
export const dismissed = ref<string[]>([])
export const positions = ref<Partial<Record<Mode, { x: number; y: number }>>>({})
export const cityList = ref<string[]>([])
const events = ref<string[]>([])

export const loaded = ref(false)
export function enabled(m: Mode, desktop = false) {
  switch (m) {
    case 'countdown':
      return desktop ? prefs.desktopTimer : prefs.showTimer
    case 'watch':
      return desktop ? prefs.desktopWatch : prefs.showWatch
    case 'tracking':
      return desktop ? trackPrefs.value.desktop : trackPrefs.value.inside
    case 'recorder':
      return desktop ? recorderPrefs.desktop : recorderPrefs.compact
    default:
      return desktop ? appearances[m].desktop : appearances[m].inside
  }
}

export async function toggleVisibility(m: Mode, desktop: boolean) {
  dismissed.value = dismissed.value.filter((k) => k !== m)

  if (m === 'tracking') {
    await setTrackingPref(desktop ? 'desktop' : 'inside')
  } else if (m === 'recorder') {
    await changePref(desktop ? 'desktop' : 'compact')
  } else if (m === 'countdown') {
    const key = desktop ? 'desktopTimer' : 'showTimer'

    prefs[key] = !prefs[key]
  } else if (m === 'watch') {
    const key = desktop ? 'desktopWatch' : 'showWatch'

    prefs[key] = !prefs[key]
  } else {
    const key = desktop ? 'desktop' : 'inside'

    appearances[m][key] = !appearances[m][key]
  }
}

export function configureWidgets() {
  const route = useRoute()
  let saved: Record<string, Style> = {}
  const { queue } = saveQueue<{
    p: string
    all: Record<Mode, Style>
    points: typeof positions.value
  }>(async ({ p, all, points }) => {
    if (active.value !== p) {
      return
    }

    for (const id of modes) {
      if (JSON.stringify(saved[id] ?? initial(id)) !== JSON.stringify(all[id])) {
        await compareRecord(p, 'widget_preferences', id, saved[id], all[id])

        if (active.value !== p) {
          return
        }

        saved[id] = all[id]
      }
    }

    await system(p, 'saveLocal', { key: 'widgets', data: points })
  })

  watch(
    [appearances, positions],
    () => {
      if (active.value && loaded.value) {
        queue({ p: active.value, all: appearances, points: positions.value })
      }
    },
    { deep: true, flush: 'sync' },
  )
  watch(
    [active, externalGeneration],
    async ([p], _, cleanup) => {
      let stale = false

      cleanup(() => {
        stale = true
      })
      loaded.value = false
      hidden.value = false
      dismissed.value = []
      events.value = []
      cityList.value = []
      Object.assign(appearances, defaults())
      positions.value = {}

      if (!p) {
        return
      }

      try {
        const list = await api<Style>(p, {
          op: 'listRecords',
          kind: 'widget_preferences',
        })
        const points = await system(p, 'localState', { key: 'widgets' })

        if (stale) {
          return
        }

        saved = {}

        for (const row of list) {
          saved[row.id] = row
          Object.assign(appearances[row.id], row)
        }

        positions.value = (points ?? {}) as typeof positions.value
        loaded.value = true
        await refresh()
      } catch (e) {
        report(e)
      }
    },
    { immediate: true, flush: 'sync' },
  )

  async function refresh() {
    const p = active.value

    if (!p || !loaded.value) {
      return
    }

    const [world] = await api<WorldPrefs>(p, { op: 'listRecords', kind: 'world_clocks' })

    if (p !== active.value) {
      return
    }

    cityList.value = world?.cities.map((c) => c.zone).filter(validZone) ?? [
      Intl.DateTimeFormat().resolvedOptions().timeZone,
    ]

    if (
      enabled('calendar') ||
      enabled('calendar', true) ||
      route.name === 'widgetCenter'
    ) {
      const now = Date.now()
      const list = await api(p, {
        op: 'listCalendarEvents',
        start: stamp(now).slice(0, 16),
        end: stamp(now + 7 * 86400000).slice(0, 16),
      })

      if (p === active.value) {
        events.value = list
          .sort((a, b) => a.start.localeCompare(b.start))
          .slice(0, 3)
          .map((e) => e.start.slice(5).replace('T', ' ') + ' ' + e.title)
      }
    }
  }

  useIntervalFn(() => refresh().catch(report), 60000)
  watch(
    () => route.name,
    () => refresh().catch(report),
  )
  watch(
    [
      () => voice.recording,
      () => currentActivity.value?.id,
      () => clocks.watch.started,
      () => clocks.countdown.started,
    ],
    () => {
      dismissed.value = dismissed.value.filter((m) => {
        if (m === 'watch' || m === 'countdown') {
          return clocks[m].started !== null || clocks[m].elapsed > 0
        }

        if (m === 'tracking') {
          return !!currentActivity.value
        }

        if (m === 'recorder') {
          return voice.recording
        }

        return true
      })
    },
  )
}

export function row(m: Mode): DesktopRow {
  const c = m === 'countdown' || m === 'watch' ? clocks[m] : undefined
  const item = currentActivity.value
  const zones = appearances.worldClock.zones.filter((z) => cityList.value.includes(z))

  return {
    mode: m,
    style: { ...appearances[m] },
    duration: m === 'countdown' ? duration.value : 0,
    done: m === 'countdown' && done.value,
    started: null,
    elapsed: 0,
    ...(c ?? {}),
    ...(m === 'recorder'
      ? { started: voice.started, elapsed: voice.elapsed, pending: !!pendingClip.value }
      : {}),
    ...(m === 'tracking' && item
      ? {
          started: item.end ? null : item.start,
          elapsed: item.end ? item.end - item.start : 0,
          project: activityName.value,
          task: activeTask.value?.title,
        }
      : {}),
    ...(m === 'worldClock' ? { lines: zones.length ? zones : cityList.value } : {}),
    ...(m === 'calendar' ? { lines: events.value } : {}),
  }
}

export const eligible = computed(() =>
  modes.filter((m) => {
    if (!active.value || !loaded.value || hidden.value || dismissed.value.includes(m)) {
      return false
    }

    if (m === 'tracking') {
      return !!currentActivity.value
    }

    if (m === 'recorder') {
      return (voice.recording || pendingClip.value) && !voice.saving
    }

    if (m === 'countdown' || m === 'watch') {
      return (
        clocks[m].started !== null ||
        clocks[m].elapsed > 0 ||
        (m === 'countdown' && done.value)
      )
    }

    return true
  }),
)
