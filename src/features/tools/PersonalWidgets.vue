<script setup lang="ts">
import { computed, ref } from 'vue'
import { useWindowSize, useEventListener } from '@vueuse/core'
import { useRoute } from 'vue-router'
import { useTracking } from './tracking'
import { useRecorder } from './recorder'
import { useClocks } from './clocks'
import { useDesktopClocks } from './useDesktopClocks'
import {
  eligible,
  positions,
  configureWidgets,
  row,
  enabled,
  appearances,
  type Mode,
} from './widgets'
import WidgetCard from './WidgetCard.vue'

useRecorder()
useTracking()
useClocks()
configureWidgets()
const handle = useDesktopClocks()
const route = useRoute()
const { width, height } = useWindowSize()
const rows = computed(() =>
  eligible.value
    .filter(
      (m) =>
        enabled(m) &&
        !(
          route.name === 'timer' &&
          (route.query.mode === 'watch' ? 'watch' : 'countdown') === m
        ) &&
        route.name !== (m === 'tracking' ? 'timeTracking' : m),
    )
    .map(row),
)
const drag = ref<{ m: Mode; x: number; y: number }>()

function place(m: Mode, x: number, y: number) {
  const box = document.getElementById('float-' + m)
  const maxX = Math.max(0, width.value - appearances[m].width)
  const maxY = Math.max(0, height.value - (box?.offsetHeight ?? 94))

  function snap(v: number, max: number) {
    return v < 12 ? 0 : v > max - 12 ? max : v
  }

  return { x: snap(x, maxX), y: snap(y, maxY) }
}

function coords(m: Mode, i: number) {
  const p = positions.value[m]
  const { x, y } = place(
    m,
    p?.x ?? width.value - appearances[m].width - 20,
    p?.y ?? height.value - 114 - i * 100,
  )

  return { left: x + 'px', top: y + 'px' }
}

function start(m: Mode, e: PointerEvent) {
  const rect = document.getElementById('float-' + m)!.getBoundingClientRect()

  drag.value = { m, x: e.clientX - rect.x, y: e.clientY - rect.y }
}

function move(m: Mode, x: number, y: number) {
  const rect = document.getElementById('float-' + m)!.getBoundingClientRect()

  positions.value[m] = place(m, rect.x + x, rect.y + y)
}

useEventListener('pointermove', (e) => {
  if (drag.value) {
    const { m, x, y } = drag.value

    positions.value[m] = place(m, e.clientX - x, e.clientY - y)
  }
})
useEventListener('pointerup', () => {
  drag.value = undefined
})
</script>

<template>
  <div
    v-for="(r, i) in rows"
    :key="r.mode"
    :id="'float-' + r.mode"
    class="fixed z-30"
    :style="coords(r.mode, i)"
    data-quiet
  >
    <WidgetCard
      :row="r"
      @move="start(r.mode, $event)"
      @nudge="(x, y) => move(r.mode, x, y)"
      @reset="delete positions[r.mode]"
      @action="handle(r.mode, $event)"
    />
  </div>
</template>
