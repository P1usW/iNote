<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useIntervalFn } from '@vueuse/core'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { ClockSnapshot, ClockAction } from './clockModel'
import WidgetCard from './WidgetCard.vue'

const widget = getCurrentWindow()
const { locale } = useI18n()
const snapshot = shallowRef<ClockSnapshot>()
const panel = ref<HTMLElement>()
let unlisten: (() => void) | undefined

function send(action: ClockAction['action']) {
  if (snapshot.value) {
    return invoke('widget_action', {
      revision: snapshot.value.revision,
      mode: snapshot.value.rows[0].mode,
      action,
    }).catch(console.error)
  }
}

function size(delta?: number[], reset = false) {
  if (snapshot.value && panel.value) {
    return invoke('widget_rendered', {
      revision: snapshot.value.revision,
      height: panel.value.offsetHeight,
      delta,
      reset,
    }).catch(console.error)
  }
}

useIntervalFn(() => size(), 5000)
onMounted(async () => {
  document.documentElement.style.background = 'transparent'
  document.body.style.background = 'transparent'
  unlisten = await widget.listen<ClockSnapshot>('clock-snapshot', async ({ payload }) => {
    snapshot.value = payload

    if (payload) {
      locale.value = payload.appearance.language
      document.documentElement.classList.toggle(
        'dark',
        payload.appearance.theme === 'dark',
      )
      await nextTick()
      await size()
    }
  })
  await widget.listen('reset-widget', () => size(undefined, true))
  await invoke('widget_ready')
})
onUnmounted(() => unlisten?.())
</script>

<template>
  <div ref="panel" v-if="snapshot">
    <WidgetCard
      desktop
      :row="snapshot.rows[0]"
      @move="widget.startDragging().catch(console.error)"
      @action="send"
      @nudge="(x, y) => size([x, y])"
      @reset="size(undefined, true)"
    />
  </div>
</template>

<style scoped>
div :deep(.mini) {
  max-height: 590px;
}
</style>
