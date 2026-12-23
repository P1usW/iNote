<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useIntervalFn } from '@vueuse/core'
import { Clock3 } from '@lucide/vue'
import { api } from '@/api'
import { active, externalGeneration } from '../profiles/session'
import { report } from '@/ui/feedback'
import { personalRoute } from '@/navigation'
import { duration, type Interval } from './activityModel'
import { paused, recovered, running } from './personal'
import { words as w } from '@/i18n'

const route = useRoute()
const router = useRouter()
const now = ref(Date.now())

useIntervalFn(() => {
  now.value = Date.now()
}, 1000)
watch(
  [active, externalGeneration],
  async ([id], _, cleanup) => {
    let stale = false

    cleanup(() => {
      stale = true
    })
    running.value = undefined
    paused.value = undefined
    recovered.value = false

    if (!id) {
      return
    }

    try {
      const session = await api<Interval>(id, { op: 'listRecords', kind: 'active_time' })

      if (!stale) {
        running.value = session[0]
        recovered.value = !!running.value
      }
    } catch (error) {
      if (!stale) {
        report(error)
      }
    }
  },
  { immediate: true, flush: 'sync' },
)
</script>

<template>
  <Transition name="float">
    <button
      v-if="running && route.name !== 'timeTracking'"
      class="active-tracker"
      data-ui-sounds
      @click="router.push(personalRoute('timeTracking'))"
    >
      <Clock3 :size="16" />
      {{ recovered ? w.unfinished.split('.')[0] : running.notes }}
      {{ duration(now - running.start) }}
    </button>
  </Transition>
</template>

<style scoped>
.active-tracker {
  position: fixed;
  right: 20px;
  bottom: 140px;
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 10px 15px;
  display: flex;
  align-items: center;
  gap: 8px;
  z-index: 32;
  max-width: 320px;
  overflow: hidden;
  white-space: nowrap;
  box-shadow: 0 4px 14px #0002;
  font-variant-numeric: tabular-nums;
}
</style>
