<script setup lang="ts">
import { ref, computed } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import {
  Pause,
  Play,
  Square,
  Repeat2,
  RotateCcw,
  X,
  GripHorizontal,
  ChevronRight,
  Inbox,
} from '@lucide/vue'
import { rowTime, displayTime, type DesktopRow, type ClockAction } from './clockModel'
import { cityName } from './worldModel'
import { title } from './widgets'
import { useI18n } from 'vue-i18n'

const props = defineProps<{ row: DesktopRow; desktop?: boolean }>()
const emit = defineEmits<{
  action: [action: ClockAction['action']]
  move: [e: PointerEvent]
  nudge: [x: number, y: number]
  reset: []
}>()
const { locale, t } = useI18n()
const now = ref(Date.now())
const timed = computed(
  () => !['calendar', 'worldClock', 'quick'].includes(props.row.mode),
)

useIntervalFn(() => {
  now.value = Date.now()

  if (
    props.desktop &&
    props.row.mode === 'countdown' &&
    props.row.started !== null &&
    !rowTime(props.row, now.value)
  ) {
    emit('action', 'expire')
  }
}, 500)
const style = computed(() => props.row.style!)

function key(e: KeyboardEvent) {
  const i = ['ArrowLeft', 'ArrowUp', 'ArrowRight', 'ArrowDown', 'Home'].indexOf(e.key)

  if (i < 0 || style.value.locked) {
    return
  }

  e.preventDefault()

  if (i === 4) {
    emit('reset')
  } else {
    emit('nudge', [-16, 0, 16, 0][i], [0, -16, 0, 16][i])
  }
}
</script>

<template>
  <div
    class="mini"
    :class="{ small: style.compact }"
    :style="{
      width: desktop ? '100%' : style.width + 'px',
      opacity: style.opacity / 100,
      background: style.bg || 'var(--card)',
      color: style.fg || 'var(--foreground)',
    }"
  >
    <header>
      <button
        class="drag"
        :title="$t('kit.moveWidget')"
        @pointerdown.left="!style.locked && emit('move', $event)"
        @keydown="key"
      >
        <GripHorizontal v-if="!style.locked" :size="16" />
        {{ title(row.mode) }}
      </button>
      <button
        :title="$t('kit.hideWidget')"
        :aria-label="$t('kit.hideWidget')"
        @click="emit('action', 'hide')"
      >
        <X :size="16" />
      </button>
    </header>
    <div class="body">
      <button class="read" @click="emit('action', 'open')">
        <template v-if="timed">
          <small v-if="row.project && !style.compact">{{ row.project }}</small>
          <strong>
            {{
              row.done
                ? t('kit.finished')
                : row.pending
                  ? t('kit.save')
                  : displayTime(rowTime(row, now), row.mode !== 'countdown').slice(0, 8)
            }}
          </strong>
        </template>
        <template v-else-if="row.mode === 'worldClock'">
          <span v-for="zone in row.lines?.slice(0, style.compact ? 2 : 12)" :key="zone">
            {{ cityName(zone, locale) }}
            <b>
              {{
                new Date(now).toLocaleTimeString(locale, {
                  timeZone: zone,
                  hour: '2-digit',
                  minute: '2-digit',
                })
              }}
            </b>
          </span>
        </template>
        <template v-else-if="row.mode === 'calendar'">
          <b>{{ new Date(now).toLocaleDateString(locale, { dateStyle: 'long' }) }}</b>
          <span v-for="line in row.lines?.slice(0, style.compact ? 1 : 3)" :key="line">
            {{ line }}
          </span>
        </template>
        <template v-else>
          ＋ {{ title(row.mode) }}
          <ChevronRight :size="16" />
        </template>
      </button>
      <button
        v-if="row.mode === 'quick'"
        :title="$t('system.inbox')"
        @click="emit('action', 'inbox')"
      >
        <Inbox :size="16" />
      </button>
      <template v-if="timed">
        <button
          v-if="!row.pending"
          class="accent"
          :title="
            t('kit.' + (row.done ? 'again' : row.started === null ? 'resume' : 'pause'))
          "
          @click="
            emit(
              'action',
              row.done ? 'repeat' : row.started === null ? 'resume' : 'pause',
            )
          "
        >
          <component
            :is="row.done ? Repeat2 : row.started === null ? Play : Pause"
            :size="16"
          />
        </button>
        <button
          v-if="row.mode === 'tracking' || row.mode === 'recorder'"
          :title="t('kit.stopSave')"
          @click="emit('action', 'stop')"
        >
          <Square :size="16" />
        </button>
        <button v-else :title="t('kit.reset')" @click="emit('action', 'reset')">
          <RotateCcw :size="16" />
        </button>
      </template>
    </div>
    <button v-if="row.task && !style.compact" @click="emit('action', 'task')">
      {{ row.task }}
    </button>
  </div>
</template>

<style scoped>
.mini {
  border-radius: 13px;
  border: 1px solid var(--border);
  padding: 6px 10px;
  box-shadow: 0 6px 18px #0001;
  max-width: 100%;
  font-size: 13px;
  overflow: auto;
  max-height: min(90vh, 590px);
  font-variant-numeric: tabular-nums;
}
header,
.body,
button,
.read span {
  display: flex;
  align-items: center;
  gap: 6px;
}
header {
  font-weight: 500;
  opacity: 0.85;
}
button {
  padding: 6px;
  border-radius: 7px;
  cursor: pointer;
  text-align: left;
  overflow-wrap: anywhere;
}
button:hover {
  background: color-mix(in srgb, currentColor 10%, transparent);
}
.drag,
.read {
  flex: 1;
  min-width: 0;
}
.drag {
  cursor: move;
  touch-action: none;
}
.read {
  display: block;
}
.read span {
  justify-content: space-between;
}
strong {
  font-size: 21px;
  display: block;
}
.small strong {
  font-size: 16px;
}
.small {
  padding: 2px 6px;
}
.small button {
  padding: 3px;
}
.accent {
  background: var(--primary);
  color: var(--primary-foreground);
}
</style>
