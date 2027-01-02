import { ref, watch, computed } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { api, batchRecords, compareRecord } from '@/api'
import { active, externalGeneration } from '../profiles/session'
import { running, paused, recovered } from './personal'
import type { Interval, Project, TaskRef } from './activityModel'
import { listTasks, taskId, type TaskRow } from './taskCatalog'
import { report } from '@/ui/feedback'
import { i18n } from '@/i18n'

const defaults = () => ({ id: 'prefs', inside: true, desktop: true })

export const trackPrefs = ref(defaults())
export const currentActivity = computed(() => running.value ?? paused.value)
export const trackRevision = ref(0)
export const activityName = ref('')
export const activeTask = ref<TaskRow>()
let saved: ReturnType<typeof defaults> | undefined

export async function setTrackingPref(field: 'inside' | 'desktop') {
  const profile = active.value!
  const row = { ...trackPrefs.value, [field]: !trackPrefs.value[field] }

  await compareRecord(profile, 'tracking_preferences', 'prefs', saved, row)

  if (profile === active.value) {
    trackPrefs.value = row
    saved = row
  }
}

export async function restoreActivity() {
  const profile = active.value

  if (!profile) {
    return
  }

  const [item] = await api<Interval>(profile, { op: 'listRecords', kind: 'active_time' })

  if (profile === active.value) {
    running.value = item?.paused ? undefined : item
    paused.value = item?.paused ? item : undefined
    trackRevision.value++
  }
}

export function useTracking() {
  watch(
    [active, externalGeneration],
    async ([profile], _, cleanup) => {
      let stale = false

      cleanup(() => {
        stale = true
      })
      running.value = undefined
      paused.value = undefined
      recovered.value = false
      trackPrefs.value = defaults()
      saved = undefined

      if (!profile) {
        return
      }

      try {
        const [prefs] = await api<ReturnType<typeof defaults>>(profile, {
          op: 'listRecords',
          kind: 'tracking_preferences',
        })

        if (stale) {
          return
        }

        saved = prefs
        trackPrefs.value = prefs ?? defaults()
        await restoreActivity()
        recovered.value = !!running.value
      } catch (e) {
        report(e)
      }
    },
    { immediate: true, flush: 'sync' },
  )

  async function update() {
    const profile = active.value
    const item = currentActivity.value

    if (!item || !profile) {
      activityName.value = ''
      activeTask.value = undefined

      return
    }

    const projects = await api<Project>(profile, {
      op: 'listRecords',
      kind: 'time_projects',
    })
    const tasks = item.task ? await listTasks(false, item.task.uid) : []

    if (profile === active.value && currentActivity.value === item) {
      activityName.value = projects.find((p) => p.id === item.parent)?.name ?? ''
      activeTask.value = tasks.find((r) => taskId(r) === taskId(item.task))
    }
  }

  watch(currentActivity, () => {
    activeTask.value = undefined
    update().catch(report)
  })
  useIntervalFn(() => update().catch(report), 15000)
}

export async function startActivity(parent: string, notes: string, task?: TaskRef) {
  if (currentActivity.value) {
    throw new Error(i18n.global.t('trackBusy'))
  }

  const id = crypto.randomUUID()
  const row: Interval = {
    id,
    parent,
    start: Date.now(),
    end: null,
    notes,
    task,
    session: id,
  }
  const profile = active.value!

  await compareRecord(profile, 'time_entries', id, undefined, row)

  if (profile === active.value) {
    running.value = row
    recovered.value = false
    trackRevision.value++
  }
}

export async function controlActivity(action: 'stop' | 'resume' | 'pause') {
  const item = currentActivity.value

  if (!item || ((action === 'resume') !== !!item.paused && action !== 'stop')) {
    return
  }

  const profile = active.value!
  const end = item.end ?? Math.max(Date.now(), item.start + 1)
  const closed = { ...item, end, paused: action === 'pause' }
  const next: Interval = {
    ...item,
    id: crypto.randomUUID(),
    start: Date.now(),
    end: null,
    paused: false,
    session: item.session ?? item.id,
  }

  await batchRecords(profile, [
    { kind: 'time_entries', id: item.id, previous: item, row: closed },
    ...(action === 'resume'
      ? [{ kind: 'time_entries' as const, id: next.id, previous: null, row: next }]
      : []),
  ])

  if (profile === active.value) {
    paused.value = action === 'pause' ? closed : undefined
    running.value = action === 'resume' ? next : undefined
    recovered.value = false
    trackRevision.value++
  }
}
