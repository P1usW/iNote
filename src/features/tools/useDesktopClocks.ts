import { activeTask, controlActivity } from './tracking'
import { eligible, row, enabled, dismissed } from './widgets'
import { quickNote } from '../system/system'
import { openTask } from './taskCatalog'
import { computed, onMounted, onUnmounted, watch } from 'vue'
import { useRouter } from 'vue-router'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { active, session } from '@/features/profiles/session'
import { personalRoute } from '@/navigation'
import { report } from '@/ui/feedback'
import { playUiSound } from '@/ui/sounds'
import { reset, tick, toggle } from './clocks'
import { finishRecording, toggleRecording } from './recorder'
import { acceptsAction, type ClockAction, type ClockSnapshot } from './clockModel'

export function useDesktopClocks() {
  if (!isTauri()) {
    return async () => {}
  }

  const router = useRouter()
  let revision = 0
  let unlisten: (() => void) | undefined
  // Only watch transitions. Both windows derive the display from the same timestamps.
  const snapshot = computed<ClockSnapshot | null>(() => {
    const rows = eligible.value.filter((m) => enabled(m, true)).map(row)

    if (!active.value || !rows.length) {
      return null
    }

    const { theme, language, uiAnimations } = session.value.settings

    return {
      profile: active.value,
      rows,
      revision: ++revision,
      appearance: { theme, language, uiAnimations },
    }
  })

  watch(snapshot, (value) => invoke('sync_widget', { snapshot: value }).catch(report), {
    immediate: true,
  })

  async function handle(command: ClockAction, inside = false) {
    if (!inside && !acceptsAction(snapshot.value, command)) {
      return
    }

    const { mode, action } = command

    if (action === 'expire') {
      tick()

      return
    }

    playUiSound(action === 'hide' ? 'close' : 'button')

    if (action === 'hide') {
      dismissed.value.push(mode)

      return
    }

    if (mode === 'quick') {
      if (action === 'inbox') {
        await router.push({ name: 'inbox', params: { profile: active.value! } })

        return
      }

      return quickNote()
    }

    if (mode === 'worldClock' || mode === 'calendar') {
      await router.push(personalRoute(mode))

      return
    }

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
    } else {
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

  return (mode: ClockAction['mode'], action: ClockAction['action']) =>
    handle({ mode, action, revision }, true).catch(report)
}
