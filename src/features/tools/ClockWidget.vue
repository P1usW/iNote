<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Timer, TimerReset, Pause, X } from '@lucide/vue'
import { active } from '@/features/profiles/session'
import { personalRoute } from '@/navigation'
import { useKit } from './kit'
import {
  clocks,
  prefs,
  done,
  total,
  remaining,
  reset,
  useClocks,
  type Mode,
} from './clocks'
import { displayTime } from './clockModel'
import { useDesktopClocks } from './useDesktopClocks'

const { l } = useKit()

useClocks()
useDesktopClocks()
const route = useRoute()
const router = useRouter()
const visible = computed(() =>
  (['countdown', 'watch'] as Mode[]).filter((m) => {
    if (
      !active.value ||
      (route.name === 'timer' &&
        (route.query.mode === 'watch' ? 'watch' : 'countdown') === m)
    ) {
      return false
    }

    if (m === 'countdown' && done.value) {
      return true
    }

    return (
      (m === 'watch' ? prefs.showWatch : prefs.showTimer) &&
      (clocks[m].started !== null || clocks[m].elapsed > 0)
    )
  }),
)
</script>

<template>
  <Transition name="float">
    <aside v-if="visible.length" class="mini-clock" data-ui-sounds>
      <div v-for="mode in visible" :key="mode">
        <button @click="router.push({ ...personalRoute('timer'), query: { mode } })">
          <component :is="mode === 'watch' ? TimerReset : Timer" class="size-4" />
          <span>{{ l(mode) }}</span>
          <Pause
            v-if="clocks[mode].started === null && !(mode === 'countdown' && done)"
            class="size-3"
          />
          <strong aria-live="off">
            {{
              mode === 'watch'
                ? displayTime(total, true).slice(0, -3)
                : done
                  ? l('finished')
                  : displayTime(remaining)
            }}
          </strong>
        </button>
        <button
          v-if="mode === 'countdown' && done"
          :aria-label="l('reset')"
          @click="reset(mode)"
        >
          <X class="size-4" />
        </button>
      </div>
    </aside>
  </Transition>
</template>

<style scoped>
.mini-clock {
  position: fixed;
  right: 20px;
  bottom: 20px;
  background: var(--popover);
  border-radius: 14px;
  box-shadow: 0 6px 25px #0002;
  border: 1px solid var(--border);
  padding: 4px;
  z-index: 35;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.mini-clock div,
.mini-clock button {
  display: flex;
  align-items: center;
}
.mini-clock button {
  flex: auto;
  gap: 10px;
  padding: 8px 12px;
  border-radius: 10px;
}
.mini-clock button:hover {
  background: var(--muted);
}
.mini-clock span {
  margin-right: auto;
}
:global(body:has(.mini-clock) .toast) {
  bottom: 110px;
}
</style>
