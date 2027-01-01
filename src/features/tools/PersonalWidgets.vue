<script setup lang="ts">
import {
  useTracking,
  activityName,
  trackPrefs,
  activeTask,
  currentActivity,
  controlActivity,
} from './tracking'
import { openTask } from './taskCatalog'
import { ref } from 'vue'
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
import { report } from '@/ui/feedback'
import { personalRoute } from '@/navigation'
import { duration } from './activityModel'
import { running } from './personal'

const route = useRoute()
const router = useRouter()
const now = ref(Date.now())

useRecorder()

useIntervalFn(() => {
  now.value = Date.now()
}, 1000)
useTracking()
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
    <div
      v-if="currentActivity && trackPrefs.inside && route.name !== 'timeTracking'"
      class="active-tracker"
      data-ui-sounds
    >
      <button
        class="flex items-center gap-1"
        @click="router.push(personalRoute('timeTracking'))"
      >
        <Clock3 :size="16" />
        <span class="max-w-20 truncate">{{ activityName }}</span>
        {{ duration((currentActivity.end ?? now) - currentActivity.start) }}
      </button>
      <button class="truncate" v-if="activeTask" @click="openTask(activeTask)">
        {{ activeTask.title }}
      </button>
      <button
        :aria-label="$t(running ? 'kit.pause' : 'kit.resume')"
        @click="controlActivity(running ? 'pause' : 'resume').catch(report)"
      >
        <component :is="running ? Pause : Play" :size="16" />
      </button>
      <button
        :aria-label="$t('kit.stopSave')"
        @click="controlActivity('stop').catch(report)"
      >
        <Square :size="16" />
      </button>
    </div>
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
