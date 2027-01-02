<script setup lang="ts">
import { computed, ref, shallowRef, watch, onMounted, onBeforeUnmount } from 'vue'
import { useRoute } from 'vue-router'
import { Play, Pause, Square, Undo2, Redo2, Mic, Scissors, Download } from '@lucide/vue'
import { api, writeDraft } from '@/api'
import { report, run, notice } from '@/ui/feedback'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { active } from '../profiles/session'
import { folders, loadFolders } from '../workspace/folders'
import { flushAll } from '../workspace/tabs'
import { useKit } from './kit'
import ToolPage from './ToolPage.vue'
import PendingStudioRecording from './PendingStudioRecording.vue'
import { media } from './mediaApi'
import { saveQueue, words as w } from './newTools'
import { base64 } from './devModel'
import {
  connectMicrophone,
  finishRecording,
  toggleRecording,
  voice,
  studioTarget,
  pendingClip,
  type ClipInfo,
} from './recorder'
import {
  length,
  total,
  edit,
  range,
  original,
  subtitles,
  invalidCues,
  timestamp,
  type Asset,
  type Clip,
  type Project,
} from './audioModel'
import { useAudioPlayer } from './audioPlayer'

const profile = active.value!
const route = useRoute()
const { l, confirmRemove, download } = useKit()
const { cursor, play, playing, stop } = useAudioPlayer(profile)
const list = ref<Project[]>([])
const p = ref<Project>()
const recordings = ref<ClipInfo[]>([])
const recording = ref('')
const wave = ref<HTMLCanvasElement>()
const peaks = shallowRef<number[]>([])
const zoom = ref(1)
const selected = ref(0)
const start = ref(0)
const end = ref(0)
const undo = shallowRef<Project[]>([])
const redo = shallowRef<Project[]>([])
const from = computed(() => Math.min(start.value, end.value))
const to = computed(() => Math.max(start.value, end.value))
const interval = computed(() => to.value - from.value > 0.001)
const duration = computed(() => total(p.value?.clips ?? []))
const clip = computed(() => p.value?.clips[selected.value])
const pending = ref(false)
const format = ref('WAV')
const quality = ref(16)
const folder = ref('')
const mark = ref('')
const invalid = computed(() => invalidCues(p.value?.cues ?? [], duration.value))
const recordingHere = computed(
  () => !!studioTarget.value && studioTarget.value === p.value?.id,
)
const controls = computed(() => ({
  speed: w('Темп', 'Speed'),
  gain: w('Громкость', 'Gain'),
  fadeIn: w('Нарастание, с', 'Fade in, s'),
  fadeOut: w('Затухание, с', 'Fade out, s'),
}))
let alive = true
let version = 0
let renders = Promise.resolve()
const draft = saveQueue<Project>(async (row) => {
  await media(profile, { op: 'save', row, new: false })
  list.value = [row, ...list.value.filter((x) => x.id !== row.id)]
})

watch(
  p,
  (v) => {
    if (v) {
      draft.queue(v)
    }
  },
  { deep: true, flush: 'sync' },
)

async function refresh() {
  list.value = await media<Project[]>(profile, { op: 'list', kind: 'audio' })
  recordings.value = await api(profile, { op: 'recordings' })
}

onMounted(async () => {
  try {
    await refresh()

    if (typeof route.query.clip === 'string' && !studioTarget.value) {
      recording.value = route.query.clip
      await create()
      await add(true)
    }
  } catch (e) {
    report(e)
  }
})
onBeforeUnmount(() => {
  alive = false
  version++
})

function render() {
  stop()
  const value = p.value
  const rev = ++version

  peaks.value = []

  if (!value?.clips.length) {
    pending.value = false

    return
  }

  pending.value = true
  const clips = value.clips.map((c) => ({ ...c }))

  renders = renders.then(async () => {
    if (rev !== version) {
      return
    }

    try {
      const result = await media<number[]>(profile, { op: 'render', id: value.id, clips })

      if (rev === version) {
        peaks.value = result
      }
    } catch (e) {
      report(e)
    } finally {
      if (rev === version) {
        pending.value = false
      }
    }
  })
}

async function open(project?: Project) {
  await draft.flush()
  await renders
  p.value = project ? JSON.parse(JSON.stringify(project)) : undefined
  undo.value = []
  redo.value = []
  selected.value = start.value = end.value = 0
  render()
}

async function create() {
  const project: Project = {
    id: crypto.randomUUID(),
    name: l('audioStudio') + ' ' + (list.value.length + 1),
    assets: [],
    clips: [],
    marks: [],
    cues: [],
  }

  await media(profile, { op: 'save', row: project, new: true })
  await open(project)
}

function clone(t: Project): Project {
  return JSON.parse(JSON.stringify(t))
}

function commit(next: Project) {
  if (!p.value) {
    return
  }

  undo.value = [...undo.value.slice(-59), clone(p.value)]
  redo.value = []
  p.value = next
  selected.value = Math.max(0, Math.min(selected.value, next.clips.length - 1))
  start.value = end.value = 0
  render()
}

function revert(forward = false) {
  const a = forward ? redo : undo
  const b = forward ? undo : redo

  if (!a.value.length || !p.value) {
    return
  }

  b.value = [...b.value, clone(p.value)]
  p.value = a.value.at(-1)
  a.value = a.value.slice(0, -1)
  start.value = end.value = selected.value = 0
  render()
}

function append(project: Project, asset: Asset) {
  return {
    ...project,
    assets: [...project.assets, asset],
    clips: [...project.clips, original(asset)],
  }
}

async function add(rec = false) {
  const project = p.value

  if (!project) {
    return
  }

  const source = rec
    ? await api(profile, { op: 'recordings', id: recording.value })
    : undefined
  const asset = crypto.randomUUID()
  const result = await media<Asset | null>(profile, {
    op: 'import',
    id: project.id,
    asset,
    data: source?.data,
  })

  if (result) {
    commit(append(project, { ...result, asset, name: source?.name ?? result.name }))
    selected.value = project.clips.length
  }
}

async function record() {
  const current = p.value

  if (!current) {
    return
  }

  await draft.flush()
  const asset = crypto.randomUUID()
  const id = current.id
  const name = l('recorder') + ' ' + new Date().toLocaleString()

  await connectMicrophone(false, {
    id,
    asset,
    async append(blob) {
      const data = base64(new Uint8Array(await blob.arrayBuffer()))

      await media(profile, { op: 'append', id, asset, data })
    },
    async complete() {
      const seconds = await media<number>(profile, { op: 'decode', asset, id })

      if (alive) {
        await draft.flush()
      }

      const projects = await media<Project[]>(profile, { op: 'list', kind: 'audio' })
      const target = projects.find((x) => x.id === id)

      if (!target) {
        throw 'missingFile'
      }

      const row = append(target, { name, length: seconds, asset })

      await media(profile, { op: 'save', row, new: false })

      if (alive) {
        if (p.value?.id === id) {
          commit(row)
        }

        await refresh().catch(report)
      }
    },
  })
}

watch(
  () => voice.revision,
  async () => {
    if (!recordingHere.value) {
      await refresh().catch(report)
    }
  },
)

function apply(clips: Clip[]) {
  if (p.value) {
    commit(edit(p.value, clips))
  }
}

function cut(mode: 'keep' | 'remove' | 'split') {
  const c = p.value!.clips

  apply(
    mode === 'keep'
      ? range(c, from.value, to.value)
      : [
          ...range(c, 0, mode === 'split' ? cursor.value : from.value),
          ...range(c, mode === 'split' ? cursor.value : to.value, Infinity),
        ],
  )
}

function update(fields: Partial<Clip>) {
  apply(p.value!.clips.map((c, i) => (i === selected.value ? { ...c, ...fields } : c)))
}

function move(i: number) {
  const clips = [...p.value!.clips]

  clips.splice(i, 0, clips.splice(selected.value, 1)[0])
  selected.value = i
  apply(clips)
}

function pick(i: number) {
  selected.value = i
  const clips = p.value!.clips

  start.value = total(clips.slice(0, i))
  end.value = start.value + length(clips[i])
  stop(start.value)
}

function draw() {
  const canvas = wave.value

  if (!canvas) {
    return
  }

  const ctx = canvas.getContext('2d')!
  const width = (canvas.width = 1000 * zoom.value)

  canvas.height = 200
  const data = peaks.value

  ctx.fillStyle = '#459b90'

  for (let i = 0; i < width; i++) {
    let max = 0

    for (
      let j = Math.floor((i * data.length) / width);
      j < Math.ceil(((i + 1) * data.length) / width);
      j++
    ) {
      max = Math.max(max, data[j])
    }

    ctx.fillRect(i, 100 - max * 90, 1, 1 + max * 180)
  }

  ctx.fillStyle = '#8495a8'
  ctx.font = '13px Inter'

  for (let i = 0; i < width; i += 145) {
    ctx.fillText(timestamp((duration.value * i) / width).slice(0, 8), i, 16)
  }
}

watch([wave, zoom, peaks], draw, { flush: 'post' })
const percent = (t: number) => (100 * t) / (duration.value || 1) + '%'

function at(e: PointerEvent) {
  const rect = wave.value!.getBoundingClientRect()

  return Math.max(0, Math.min(1, (e.clientX - rect.x) / rect.width)) * duration.value
}

function down(e: PointerEvent) {
  wave.value!.setPointerCapture(e.pointerId)
  const time = at(e)

  start.value = end.value = time
  stop(time)
}

function drag(e: PointerEvent) {
  if (wave.value!.hasPointerCapture(e.pointerId)) {
    end.value = at(e)
  }
}

function listen() {
  if (playing.value) {
    stop(cursor.value)

    return
  }

  const a = interval.value ? from.value : 0
  const b = interval.value ? to.value : duration.value

  return play(p.value!.id, cursor.value >= a && cursor.value < b ? cursor.value : a, b)
}

function saveAudio(part: boolean) {
  return run(async () => {
    if (
      await media<boolean>(profile, {
        op: 'export',
        id: p.value!.id,
        mp3: format.value === 'MP3',
        quality: quality.value,
        from: part ? from.value : 0,
        to: part ? to.value : duration.value,
      })
    ) {
      notice.value = l('save')
    }
  })
}

function markdown(project: Project) {
  return run(async () => {
    await flushAll()
    await writeDraft(
      profile,
      folder.value,
      project.name.trim() + '.md',
      subtitles(project.cues, 'md'),
    )
    await loadFolders()
    notice.value = l('save')
  })
}

function addMark() {
  p.value?.marks.push({ at: cursor.value, name: mark.value || timestamp(cursor.value) })
  mark.value = ''
}

function seek(time: number) {
  stop(time)
  start.value = end.value = time
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button v-if="p" :disabled="recordingHere" @click="run(() => open())">
        ← {{ w('Все проекты', 'Projects') }}
      </button>
      <button v-else class="primary" :disabled="!!studioTarget" @click="run(create)">
        ＋ {{ w('Новый проект', 'New project') }}
      </button>
    </template>
    <PendingStudioRecording />
    <template v-if="!p">
      <p class="hint">
        {{
          w(
            'Проекты и исходники хранятся только на этом устройстве.',
            'Projects and sources are stored on this device only.',
          )
        }}
      </p>
      <div v-for="project in list" :key="project.id" class="line">
        <button class="grow" :disabled="!!studioTarget" @click="run(() => open(project))">
          {{ project.name }} · {{ timestamp(total(project.clips)) }}
        </button>
        <button
          :disabled="!!studioTarget"
          @click="
            confirmRemove(async () => {
              await media(profile, { op: 'delete', kind: 'audio', id: project.id })
              await refresh()
            })
          "
        >
          {{ l('remove') }}
        </button>
      </div>
    </template>
    <template v-else>
      <div class="line">
        <input
          class="grow"
          v-model="p.name"
          :disabled="recordingHere"
          @blur="p.name = p.name.trim() || l('audioStudio')"
        />
        <button
          v-if="!recordingHere"
          :disabled="voice.recording || voice.saving || voice.connecting || !!pendingClip"
          @click="record().catch(report)"
        >
          <Mic :size="16" />
          {{ w('Записать', 'Record') }}
        </button>
        <template v-else-if="!pendingClip">
          <button v-if="voice.recording" @click="toggleRecording">
            {{ l(voice.started === null ? 'resume' : 'pause') }}
          </button>
          <button :disabled="voice.saving" @click="finishRecording().catch(report)">
            {{ l('stopSave') }}
          </button>
        </template>
      </div>
      <p class="bad" v-if="voice.error">{{ l(voice.error) }}</p>
      <fieldset class="stack" :disabled="recordingHere" data-quiet>
        <div class="line">
          <button class="primary" @click="run(() => add())">
            ＋ {{ w('Импорт аудио', 'Import audio') }}
          </button>
          <template v-if="recordings.length">
            <AppSelect
              class="grow"
              :options="recordings.map((c) => ({ value: c.id, label: c.name }))"
              v-model="recording"
              :placeholder="l('recorder')"
            />
            <button :disabled="!recording" @click="run(() => add(true))">
              {{ w('Добавить запись', 'Add recording') }}
            </button>
          </template>
          <button :disabled="!undo.length" @click="revert()"><Undo2 :size="16" /></button>
          <button :disabled="!redo.length" @click="revert(true)">
            <Redo2 :size="16" />
          </button>
          <button :disabled="!p.assets.length" @click="apply(p.assets.map(original))">
            {{ w('Исходное звучание', 'Restore originals') }}
          </button>
        </div>
        <section class="panel">
          <div class="line">
            <strong class="number grow">
              {{ timestamp(cursor) }} / {{ timestamp(duration) }}
            </strong>
            <span v-if="pending">{{ w('Обработка…', 'Rendering…') }}</span>
            <label>
              {{ w('Масштаб', 'Zoom') }} ×{{ zoom }}
              <input type="range" min="1" max="16" v-model.number="zoom" />
            </label>
          </div>
          <div class="track">
            <div :style="{ width: zoom * 100 + '%' }" class="relative">
              <canvas ref="wave" @pointerdown.left="down" @pointermove="drag" />
              <div
                class="selection"
                :style="{ left: percent(from), width: percent(to - from) }"
              />
              <div class="needle" :style="{ left: percent(cursor) }" />
              <div
                class="needle mark"
                v-for="(m, i) in p.marks"
                :key="i"
                :style="{ left: percent(m.at) }"
              />
            </div>
          </div>
          <div class="line">
            <button class="primary" :disabled="!peaks.length" @click="listen">
              <component :is="playing ? Pause : Play" :size="16" />
              {{ playing ? l('pause') : w('Слушать', 'Play') }}
            </button>
            <button @click="stop()"><Square :size="16" /></button>
            <input
              class="w-28"
              type="number"
              step=".01"
              min="0"
              :max="duration"
              v-model.number="start"
              @change="start = Math.max(0, Math.min(Number(start), duration))"
            />
            –
            <input
              class="w-28"
              type="number"
              step=".01"
              min="0"
              :max="duration"
              v-model.number="end"
              @change="end = Math.max(0, Math.min(Number(end), duration))"
            />
            <button @click="start = end = 0">
              {{ w('Снять выделение', 'Deselect') }}
            </button>
          </div>
          <div class="line">
            <button :disabled="cursor <= 0 || cursor >= duration" @click="cut('split')">
              <Scissors :size="15" />
              {{ w('Разделить', 'Split') }}
            </button>
            <button :disabled="!interval" @click="cut('remove')">
              {{ w('Вырезать', 'Cut') }}
            </button>
            <button :disabled="!interval" @click="cut('keep')">
              {{ w('Оставить выделенное', 'Trim to selection') }}
            </button>
            <input v-model="mark" :placeholder="w('Метка', 'Marker')" class="grow" />
            <button :disabled="!duration" @click="addMark">＋</button>
          </div>
          <div v-if="p.marks.length" class="line">
            <span v-for="(m, i) in p.marks" :key="i">
              <button @click="seek(m.at)">
                {{ m.name }}
              </button>
              <button @click="p.marks.splice(i, 1)">×</button>
            </span>
          </div>
        </section>
        <div v-if="clip" class="panel">
          <div class="line">
            <button
              v-for="(c, i) in p.clips"
              :key="i"
              :aria-pressed="selected === i"
              @click="pick(i)"
            >
              {{ i + 1 }} · {{ p.assets.find((x) => x.asset === c.asset)?.name }} ·
              {{ length(c).toFixed(2) }}s
            </button>
            <button :disabled="!selected" @click="move(selected - 1)">←</button>
            <button
              :disabled="selected === p.clips.length - 1"
              @click="move(selected + 1)"
            >
              →
            </button>
          </div>
          <div class="fields">
            <label v-for="(name, k) in controls" :key="k">
              {{ name }} · {{ clip[k] }}
              <input
                type="range"
                :min="k === 'speed' ? 0.5 : 0"
                :max="k === 'speed' ? 2 : k === 'gain' ? 4 : Math.min(length(clip), 30)"
                :step="0.05"
                :value="clip[k]"
                @change="
                  update({ [k]: Number(($event.target as HTMLInputElement).value) })
                "
              />
            </label>
            <label>
              <input
                type="checkbox"
                :checked="clip.normalize"
                @change="update({ normalize: !clip.normalize })"
              />
              {{ w('Нормализация', 'Normalize') }}
            </label>
          </div>
        </div>
        <div class="line">
          <AppSelect
            v-model="format"
            :options="['WAV', 'MP3']"
            @change="(v) => (quality = v === 'WAV' ? 16 : 192)"
          />
          <AppSelect
            v-model="quality"
            :options="
              (format === 'WAV' ? [16, 24] : [128, 192, 256, 320]).map((value) => ({
                value,
                label: value + (format === 'WAV' ? ' bit' : ' kbps'),
              }))
            "
          />
          <button class="primary" :disabled="!peaks.length" @click="saveAudio(false)">
            <Download :size="16" />
            {{ w('Вся запись', 'Full audio') }}
          </button>
          <button :disabled="!peaks.length || !interval" @click="saveAudio(true)">
            {{ w('Выделение', 'Selection') }}
          </button>
        </div>
        <section class="panel">
          <div class="line">
            <h2 class="grow">{{ w('Субтитры', 'Subtitles') }}</h2>
            <button
              :disabled="!duration"
              @click="
                p.cues.push({
                  from: interval ? from : cursor,
                  to: interval ? to : Math.min(duration, cursor + 3),
                  text: '',
                })
              "
            >
              ＋ {{ w('Реплика', 'Cue') }}
            </button>
          </div>
          <div v-for="(cue, i) in p.cues" :key="i" class="line">
            <button
              :disabled="!peaks.length || cue.from < 0 || cue.to > duration"
              @click="play(p.id, cue.from, cue.to)"
            >
              <Play :size="15" />
            </button>
            <input
              v-model.number="cue.from"
              type="number"
              step=".001"
              min="0"
              :max="duration"
              class="w-28"
            />
            –
            <input
              v-model.number="cue.to"
              type="number"
              step=".001"
              min="0"
              :max="duration"
              class="w-28"
            />
            <input v-model="cue.text" class="grow" />
            <button v-if="cue.review" @click="cue.review = false">
              {{ w('Проверено', 'Mark reviewed') }} ✓
            </button>
            <button @click="p.cues.splice(i, 1)">×</button>
          </div>
          <p v-if="invalid" class="bad">
            {{
              w(
                'Проверьте текст, интервалы и пересечения реплик.',
                'Check cue text, timing and overlaps.',
              )
            }}
          </p>
          <div v-if="p.cues.length" class="line">
            <button
              v-for="ext in ['srt', 'vtt', 'md'] as const"
              :key="ext"
              :disabled="invalid"
              @click="download('subtitles.' + ext, subtitles(p.cues, ext))"
            >
              {{ ext.toUpperCase() }}
            </button>
            <AppSelect
              class="grow"
              v-model="folder"
              :options="folders.map((f) => f.path)"
              :placeholder="w('Папка iNote', 'iNote folder')"
            />
            <button :disabled="invalid || !folder" @click="markdown(p)">
              {{ w('Создать заметку', 'Create note') }}
            </button>
          </div>
        </section>
      </fieldset>
    </template>
  </ToolPage>
</template>

<style scoped>
.track {
  overflow-x: auto;
  background: var(--muted);
  border-radius: 10px;
}
canvas {
  display: block;
  width: 100%;
  height: 190px;
  touch-action: none;
  cursor: crosshair;
}
.selection,
.needle {
  position: absolute;
  inset-block: 0;
  pointer-events: none;
  background: #5497ed36;
}
.needle {
  width: 2px;
  background: #d75b45;
}
.needle.mark {
  background: #ce982c;
}
</style>
