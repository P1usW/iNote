<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useIntervalFn, usePreferredReducedMotion } from '@vueuse/core'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  GripHorizontal,
  Mic,
  Square,
  Pause,
  Play,
  RotateCcw,
  Repeat2,
  Timer,
  TimerReset,
  X,
} from '@lucide/vue'
import {
  displayTime,
  rowTime,
  type ClockAction,
  type ClockSnapshot,
  type DesktopRow,
} from './clockModel'

const widget = getCurrentWindow()
const { t, locale } = useI18n()
const reducedMotion = usePreferredReducedMotion()
const snapshot = shallowRef<ClockSnapshot | null>(null)
const panel = ref<HTMLElement>()
const now = ref(Date.now())
let unlisten: (() => void) | undefined
let notified: number | undefined

function send(row: DesktopRow, action: ClockAction['action']) {
  if (snapshot.value) {
    return invoke('widget_action', {
      revision: snapshot.value.revision,
      mode: row.mode,
      action,
    }).catch(console.error)
  }
}

function updateTime() {
  now.value = Date.now()
  const current = snapshot.value
  const timer = current?.rows.find((item) => item.mode === 'countdown')

  if (
    current &&
    timer &&
    timer.started !== null &&
    !rowTime(timer, now.value) &&
    notified !== current.revision
  ) {
    // Wake the main clock if the minimized webview's interval is throttled.
    notified = current.revision

    return send(timer, 'expire')
  }
}

const interval = useIntervalFn(updateTime, 150, { immediate: false })

watch([snapshot, reducedMotion], ([value, preference]) => {
  document.documentElement.dataset.motion =
    value?.appearance.uiAnimations && preference !== 'reduce' ? 'on' : 'off'
})

async function render(value: ClockSnapshot | null) {
  interval.pause()
  snapshot.value = value

  if (!value) {
    return
  }

  locale.value = value.appearance.language
  document.documentElement.lang = value.appearance.language
  document.documentElement.classList.toggle('dark', value.appearance.theme === 'dark')
  await updateTime()

  if (value !== snapshot.value) {
    return
  }

  if (value.rows.some((row) => row.started !== null)) {
    interval.resume()
  }

  await nextTick()

  if (panel.value && snapshot.value === value) {
    await invoke('widget_rendered', {
      revision: value.revision,
      height: panel.value.offsetHeight,
    })
  }
}

onMounted(async () => {
  unlisten = await widget.listen<ClockSnapshot | null>(
    'clock-snapshot',
    ({ payload }) => {
      render(payload).catch(console.error)
    },
  )

  await invoke('widget_ready')
})
onUnmounted(() => unlisten?.())

function time(row: DesktopRow) {
  const ms = rowTime(row, now.value)

  if (row.mode !== 'countdown') {
    return displayTime(ms, true).slice(0, -3)
  }

  return row.done || !ms ? t('kit.finished') : displayTime(ms)
}

function control(row: DesktopRow) {
  if (row.done) {
    return { icon: Repeat2, label: t('kit.again'), action: 'repeat' } as const
  }

  return row.started === null
    ? ({ icon: Play, label: t('kit.resume'), action: 'resume' } as const)
    : ({ icon: Pause, label: t('kit.pause'), action: 'pause' } as const)
}
</script>

<template>
  <main v-if="snapshot" ref="panel">
    <header>
      <div
        class="handle"
        :title="t('kit.moveWidget')"
        @mousedown.left="widget.startDragging().catch(console.error)"
      >
        <img src="../../assets/mark.svg" alt="" draggable="false" />
        iNote
        <GripHorizontal :size="16" />
      </div>
      <button
        :title="t('kit.hideWidget')"
        :aria-label="t('kit.hideWidget')"
        @click="send(snapshot.rows[0], 'hide')"
      >
        <X :size="15" />
      </button>
    </header>
    <section
      v-for="row in snapshot.rows"
      :key="row.mode"
      :aria-label="row.mode === 'tracking' ? row.project : t('kit.' + row.mode)"
    >
      <button
        v-if="row.mode === 'tracking' && row.task"
        class="max-w-16"
        :title="row.task"
        @click="send(row, 'task')"
      >
        <span class="truncate">{{ row.task }}</span>
      </button>
      <button class="readout" @click="send(row, 'open')">
        <component
          :is="row.mode === 'recorder' ? Mic : row.mode === 'watch' ? TimerReset : Timer"
          :size="19"
        />
        <span>
          <small v-if="row.mode === 'tracking'" class="max-w-24 truncate">
            {{ row.project }}
          </small>
          <small v-else>
            {{
              t(
                'kit.' +
                  (row.mode === 'recorder'
                    ? row.started === null
                      ? 'micPaused'
                      : 'micLive'
                    : row.mode),
              )
            }}
          </small>
          <strong aria-live="off">{{ time(row) }}</strong>
        </span>
      </button>
      <button
        class="control"
        :title="control(row).label"
        :aria-label="control(row).label"
        @click="send(row, control(row).action)"
      >
        <component :is="control(row).icon" :size="16" />
      </button>
      <button
        :title="
          t(
            row.mode === 'tracking' || row.mode === 'recorder'
              ? 'kit.stopSave'
              : 'kit.reset',
          )
        "
        :aria-label="
          t(
            row.mode === 'tracking' || row.mode === 'recorder'
              ? 'kit.stopSave'
              : 'kit.reset',
          )
        "
        @click="
          send(row, row.mode === 'tracking' || row.mode === 'recorder' ? 'stop' : 'reset')
        "
      >
        <component
          :is="row.mode === 'tracking' || row.mode === 'recorder' ? Square : RotateCcw"
          :size="16"
        />
      </button>
      <div v-if="row.mode === 'countdown'" class="progress">
        <div :style="{ width: (100 * rowTime(row, now)) / row.duration + '%' }" />
      </div>
    </section>
  </main>
</template>

<style scoped>
:global(body) {
  overflow: hidden;
  user-select: none;
}
main {
  /* A hidden GTK webview may have no width yet, but its height is measured before showing. */
  box-sizing: border-box;
  width: 312px;
  background: var(--card);
  border: 1px solid var(--border);
  color: var(--card-foreground);
  padding: 0 9px 5px;
}
header,
section,
.handle,
button {
  display: flex;
  align-items: center;
}
header {
  height: 32px;
  color: var(--muted-foreground);
  font-size: 12px;
  font-weight: 600;
}
.handle {
  cursor: grab;
  flex: 1;
  height: 100%;
  gap: 5px;
  padding-left: 6px;
}
.handle img {
  width: 14px;
}
.handle svg {
  position: absolute;
  left: calc(50% - 8px);
  opacity: 0.55;
}
button {
  justify-content: center;
  cursor: pointer;
  height: 32px;
  min-width: 32px;
  border-radius: 8px;
}
header button {
  height: 25px;
  min-width: 25px;
}
button:hover {
  background: var(--muted);
  color: var(--foreground);
}
button:focus-visible {
  outline: 2px solid var(--ring);
}
section {
  position: relative;
  gap: 4px;
  border-top: 1px solid var(--border);
  padding: 4px 0;
}
.readout {
  flex: 1;
  height: 49px;
  justify-content: flex-start;
  text-align: left;
  padding-left: 7px;
  gap: 10px;
}
.readout svg {
  color: #479d7d;
}
small,
strong {
  display: block;
}
small {
  color: var(--muted-foreground);
  font-size: 11px;
  line-height: 15px;
}
strong {
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.025em;
  font-size: 20px;
  line-height: 24px;
  font-weight: 600;
}
.control {
  background: var(--primary);
  color: var(--primary-foreground);
}
.control:hover {
  background: color-mix(in srgb, var(--primary) 85%, var(--card));
  color: var(--primary-foreground);
}
.progress {
  position: absolute;
  inset: auto 0 -1px;
  height: 2px;
  background: var(--muted);
}
.progress div {
  height: 100%;
  background: #4fab89;
}
:global(html[data-motion='on']) button {
  transition: background-color var(--motion-fast);
}
</style>
