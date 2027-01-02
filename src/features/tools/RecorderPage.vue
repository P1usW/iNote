<script setup lang="ts">
import { computed, ref, shallowRef, watch, onMounted, onUnmounted } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { Mic, Pause, Play, Square } from '@lucide/vue'
import { api, compareRecord } from '@/api'
import { active } from '@/features/profiles/session'
import { ask } from '@/ui/pageActions'
import { report, run } from '@/ui/feedback'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { useKit } from './kit'
import { duration } from './activityModel'
import { elapsed } from './clockModel'
import {
  voice,
  recorderPrefs,
  prefsReady,
  microphones,
  changePref,
  extension,
  stopTest,
  listMicrophones,
  connectMicrophone,
  finishRecording,
  toggleRecording,
  pendingClip,
  studioTarget,
  type Clip,
  type ClipInfo,
} from './recorder'
import ToolPage from './ToolPage.vue'
import PendingStudioRecording from './PendingStudioRecording.vue'
import { personalRoute } from '@/navigation'

const { l, locale, download, confirmRemove } = useKit()
const profile = active.value!
const now = ref(Date.now())
const clips = shallowRef<ClipInfo[]>([])
const selected = shallowRef<Clip>()
const url = ref('')
const devices = computed(() => [
  { value: '', label: l('micDefault') },
  ...microphones.value
    .filter((d) => d.deviceId)
    .map((d, i) => ({
      value: d.deviceId,
      label: d.label || l('microphone') + ' ' + (i + 1),
    })),
])

useIntervalFn(() => {
  now.value = Date.now()
}, 200)

function refreshDevices() {
  return listMicrophones().catch(report)
}

onMounted(() => {
  navigator.mediaDevices?.addEventListener('devicechange', refreshDevices)

  return refreshDevices()
})
onUnmounted(() => {
  stopTest()
  navigator.mediaDevices?.removeEventListener('devicechange', refreshDevices)
})

function audioBlob(clip: Clip) {
  const raw = atob(clip.data)
  const bytes = new Uint8Array(raw.length)

  for (let i = 0; i < raw.length; i++) {
    bytes[i] = raw.charCodeAt(i)
  }

  return new Blob([bytes], { type: clip.mime })
}

const audio = computed(() => (selected.value ? audioBlob(selected.value) : undefined))

watch(audio, (clip, _, cleanup) => {
  if (!clip) {
    url.value = ''

    return
  }

  const src = URL.createObjectURL(clip)

  url.value = src
  cleanup(() => URL.revokeObjectURL(src))
})

async function refresh() {
  clips.value = await api(profile, { op: 'recordings' })
}

watch(
  () => voice.revision,
  () => refresh().catch(report),
  { immediate: true },
)

function select(id: string) {
  return run(async () => {
    selected.value = await api(profile, { op: 'recordings', id })
  })
}

function rename(clip: Clip) {
  ask({
    title: l('rename'),
    text: clip.name,
    confirm: l('save'),
    async submit(name) {
      const row = { ...clip, name }

      await compareRecord(profile, 'recordings', row.id, clip, row)
      selected.value = row
      await refresh()
    },
  })
}

function remove(clip: Clip) {
  confirmRemove(async () => {
    await compareRecord(profile, 'recordings', clip.id, clip, null)
    selected.value = undefined
    await refresh()
  })
}

async function exportClip(clip: Clip) {
  if (audio.value) {
    await download('voice-' + clip.at + '.' + extension(clip.mime), audio.value)
  }
}
</script>

<template>
  <ToolPage>
    <PendingStudioRecording />
    <div class="panel">
      <div class="line">
        <AppSelect
          class="grow"
          v-model="voice.device"
          :options="devices"
          :disabled="voice.connecting || voice.recording"
          :aria-label="l('microphone')"
          @change="stopTest"
        />
        <button
          v-if="!voice.recording"
          :disabled="voice.connecting || !!pendingClip"
          @click="voice.testing ? stopTest() : connectMicrophone(true)"
        >
          {{ l(voice.testing ? 'stopTest' : 'testMic') }}
        </button>
      </div>
      <meter
        class="w-full"
        :aria-label="l('signal')"
        :value="voice.level"
        min="0"
        max="100"
      />
      <div class="line">
        <strong class="number text-4xl">{{ duration(elapsed(voice, now)) }}</strong>
        <span class="grow">
          {{ voice.recording ? l(voice.started === null ? 'micPaused' : 'micLive') : '' }}
        </span>
        <button
          v-if="!voice.recording && !pendingClip"
          class="primary"
          :disabled="voice.connecting || voice.saving"
          @click="connectMicrophone()"
        >
          <Mic :size="16" />
          {{ l('start') }}
        </button>
        <template v-else>
          <button
            v-if="voice.recording"
            :disabled="voice.saving"
            @click="toggleRecording"
          >
            <component :is="voice.started === null ? Play : Pause" :size="16" />
            {{ l(voice.started === null ? 'resume' : 'pause') }}
          </button>
          <button
            v-if="!studioTarget || !pendingClip"
            class="primary"
            :disabled="voice.saving"
            @click="finishRecording().catch(report)"
          >
            <Square :size="15" />
            {{ l(pendingClip ? 'save' : 'stopSave') }}
          </button>
          <button
            v-if="pendingClip && !studioTarget && !voice.saving"
            @click="
              download('voice.' + extension(pendingClip.info.mime), pendingClip.audio)
            "
          >
            {{ l('download') }}
          </button>
          <button
            v-if="pendingClip && !studioTarget && !voice.saving"
            @click="
              confirmRemove(async () => {
                pendingClip = undefined
              })
            "
          >
            {{ l('remove') }}
          </button>
        </template>
      </div>
      <p v-if="voice.error" role="alert" class="bad">{{ l(voice.error) }}</p>
      <small>{{ studioTarget ? l('audioStudio') : l('micCap') }}</small>
      <div class="line">
        <label v-for="key in ['compact', 'desktop'] as const" :key="key">
          <input
            type="checkbox"
            :disabled="!prefsReady"
            :checked="recorderPrefs[key]"
            @change="run(() => changePref(key))"
          />
          {{ l(key === 'compact' ? 'widget' : 'desktopWidget') }}
        </label>
      </div>
    </div>
    <div class="columns">
      <div class="panel">
        <h2>{{ l('recordings') }} · {{ clips.length }}</h2>
        <button
          v-for="clip in clips"
          :key="clip.id"
          :aria-pressed="selected?.id === clip.id"
          class="flex-wrap"
          @click="select(clip.id)"
        >
          <span class="grow text-left">
            {{ clip.name }}
            <br />
            {{ new Date(clip.at).toLocaleString(locale) }}
          </span>
          {{ duration(clip.duration) }}
        </button>
      </div>
      <div v-if="selected" class="panel">
        <h2 class="wrap">{{ selected.name }}</h2>
        <audio class="w-full" :src="url" controls preload="metadata" />
        <div class="line">
          <button @click="rename(selected)">{{ l('rename') }}</button>
          <button
            @click="
              $router.push({
                ...personalRoute('audioStudio'),
                query: { clip: selected.id },
              })
            "
          >
            {{ l('audioStudio') }}
          </button>
          <button @click="exportClip(selected)">{{ l('download') }}</button>
          <button @click="remove(selected)">{{ l('remove') }}</button>
        </div>
      </div>
    </div>
  </ToolPage>
</template>
