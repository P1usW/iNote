<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useIntervalFn } from '@vueuse/core'
import { Clock3, Mic, Pause, Play, Square } from '@lucide/vue'
import {
  useRecorder,
  voice,
  recorderPrefs,
  finishRecording,
  toggleRecording,
  pendingClip,
} from './recorder'
import { elapsed } from './clockModel'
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

useRecorder()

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
  <aside
    v-if="
      ((voice.recording && recorderPrefs.compact) || pendingClip) &&
      route.name !== 'recorder'
    "
    class="active-tracker voice"
    data-ui-sounds
  >
    <button
      class="flex items-center gap-2"
      @click="router.push(personalRoute('recorder'))"
    >
      <Mic :size="16" class="text-destructive" />
      {{
        $t(
          pendingClip
            ? 'kit.save'
            : voice.started === null
              ? 'kit.micPaused'
              : 'kit.micLive',
        )
      }}
      {{ duration(elapsed(voice, now)) }}
    </button>
    <button
      v-if="voice.recording"
      :disabled="voice.saving"
      :aria-label="$t(voice.started === null ? 'kit.resume' : 'kit.pause')"
      @click="toggleRecording"
    >
      <component :is="voice.started === null ? Play : Pause" :size="16" />
    </button>
    <button
      :disabled="voice.saving"
      :aria-label="$t('kit.stopSave')"
      @click="finishRecording().catch(report)"
    >
      <Square :size="16" />
    </button>
  </aside>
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
.active-tracker.voice {
  bottom: 198px;
}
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
