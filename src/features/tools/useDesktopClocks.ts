import {
  activityName,
  activeTask,
  currentActivity,
  trackPrefs,
  controlActivity,
} from './tracking'
import { openTask } from './taskCatalog'
import { computed, onMounted, onUnmounted, watch } from 'vue'
import { useRouter } from 'vue-router'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { active, session } from '@/features/profiles/session'
import { personalRoute } from '@/navigation'
import { report } from '@/ui/feedback'
import { playUiSound } from '@/ui/sounds'
import { clocks, done, duration, prefs, reset, tick, toggle } from './clocks'
import { voice, recorderPrefs, finishRecording, toggleRecording } from './recorder'
import {
  acceptsAction,
  desktopRows,
  type ClockAction,
  type ClockSnapshot,
} from './clockModel'

export function useDesktopClocks() {
  if (!isTauri()) {
    return
  }

  const router = useRouter()
  let revision = 0
  let unlisten: (() => void) | undefined
  // Only watch transitions. Both windows derive the display from the same timestamps.
  const snapshot = computed<ClockSnapshot | null>(() => {
    const rows = active.value
      ? desktopRows(clocks, prefs, duration.value, done.value)
      : []

    if (active.value && recorderPrefs.desktop && voice.recording && !voice.saving) {
      rows.push({
        mode: 'recorder',
        started: voice.started,
        elapsed: voice.elapsed,
        duration: 0,
        done: false,
      })
    }

    const item = currentActivity.value

    if (active.value && item && trackPrefs.value.desktop) {
      rows.push({
        mode: 'tracking',
        started: item.end ? null : item.start,
        elapsed: item.end ? item.end - item.start : 0,
        duration: 0,
        done: false,
        project: activityName.value,
        task: activeTask.value?.title,
      })
    }

    if (!rows.length) {
      return null
    }

    const { theme, language, uiAnimations } = session.value.settings

    return { rows, revision: ++revision, appearance: { theme, language, uiAnimations } }
  })

  watch(snapshot, (value) => invoke('sync_widget', { snapshot: value }).catch(report), {
    immediate: true,
  })

  async function handle(command: ClockAction) {
    if (!acceptsAction(snapshot.value, command)) {
      return
    }

    const { mode, action } = command

    if (action === 'expire') {
      tick()

      return
    }

    playUiSound(action === 'hide' ? 'close' : 'button')

    if (mode === 'tracking') {
      if (action === 'open') {
        await router.push(personalRoute('timeTracking'))
      } else if (action === 'task' && activeTask.value) {
        await openTask(activeTask.value)
      } else if (action === 'stop' || action === 'pause' || action === 'resume') {
        await controlActivity(action)
      }

      return
    }

    if (mode === 'recorder') {
      if (action === 'open') {
        await router.push(personalRoute('recorder'))
      } else if (action === 'stop') {
        await finishRecording()
      } else if (action === 'pause' || action === 'resume') {
        toggleRecording()
      }

      return
    }

    if (action === 'open') {
      await router.push({ ...personalRoute('timer'), query: { mode } })
    } else if (action === 'reset') {
      reset(mode)
    } else if (action !== 'hide') {
      await toggle(mode)
    }
  }

  onMounted(async () => {
    unlisten = await getCurrentWindow().listen<ClockAction>(
      'clock-action',
      ({ payload }) => {
        handle(payload).catch(report)
      },
    )
  })
  onUnmounted(() => unlisten?.())
}
