<script setup lang="ts">
import { ref, shallowRef, computed, watch, onMounted } from 'vue'
import { useEventListener } from '@vueuse/core'
import {
  Camera,
  Clipboard,
  Pin,
  Download,
  Undo2,
  Redo2,
  Crop,
  MoveUpRight,
  Square,
  Type,
  Highlighter,
  ListOrdered,
  Shield,
  Eye,
  PenLine,
  Trash2,
} from '@lucide/vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { active } from '../profiles/session'
import { shortcut, screenKey, registerKey } from '../system/system'
import { run, report, notice } from '@/ui/feedback'
import ToolPage from './ToolPage.vue'
import { useKit } from './kit'
import { words as w, auxiliary } from './newTools'
import { media, type Source, type Shot } from './mediaApi'
import {
  paint,
  rectangle,
  type Frame,
  type Mark,
  type Sheet,
  type Tool,
} from './screenshot'

const { l, confirmRemove } = useKit()
const profile = active.value!
const sources = ref<Source[]>([])
const mode = ref('monitor')
const selected = ref(0)
const delay = ref(0)
const key = ref(screenKey.value)
const history = ref<Shot[]>([])
const historyKey = 'capture-history-' + profile
const policy = ref(Number(localStorage.getItem(historyKey) ?? 1))

watch(policy, (v) => localStorage.setItem(historyKey, String(v)))
const canvas = ref<HTMLCanvasElement>()
const sheet = shallowRef<Sheet>({ frames: [], horizontal: false })
const frames = computed(() => sheet.value.frames)
const current = ref(0)
const preview = ref(false)
const zoom = ref(100)
const tool = ref<Tool>('arrow')
const color = ref('#e14141')
const size = ref(5)
const label = ref('')
const draft = shallowRef<Mark>()
const region = shallowRef<Frame>()
const undo = shallowRef<Sheet[]>([])
const redo = shallowRef<Sheet[]>([])
const tools: Tool[] = ['crop', 'arrow', 'box', 'text', 'marker', 'step', 'cover']
const names = computed(() =>
  w(
    'Обрезка|Стрелка|Рамка|Подпись|Маркер|Шаг|Скрыть данные',
    'Crop|Arrow|Box|Caption|Highlight|Step|Redact',
  ).split('|'),
)
const options = computed(() =>
  sources.value
    .filter((s) => s.target === (mode.value === 'region' ? 'monitor' : mode.value))
    .map((s) => ({ value: s.id, label: s.name })),
)

watch(options, (x) => {
  if (!x.some((v) => v.value === selected.value)) {
    selected.value = x[0]?.value ?? 0
  }
})
const kinds = computed(() =>
  [
    ...new Set(
      sources.value.flatMap((s) =>
        s.target === 'monitor' ? ['monitor', 'region'] : [s.target],
      ),
    ),
  ].map((value) => ({
    value,
    label: {
      monitor: w('Монитор', 'Monitor'),
      region: w('Область', 'Region'),
      window: w('Окно', 'Window'),
      portal: 'Wayland',
    }[value]!,
  })),
)

async function refresh() {
  sources.value = await media<Source[]>(profile, { op: 'sources' })

  if (!sources.value.length) {
    report(
      w(
        'Нет доступных источников. Проверьте разрешение на захват экрана.',
        'No capture sources. Check screen recording permissions.',
      ),
    )
  }

  if (!kinds.value.some((k) => k.value === mode.value)) {
    mode.value = kinds.value[0]?.value ?? 'monitor'
  }
}

async function load() {
  history.value = await media<Shot[]>(profile, { op: 'list', kind: 'screen' })
}

onMounted(() => Promise.all([refresh(), load()]).catch(report))
const visible = computed(() =>
  region.value ? { frames: [region.value], horizontal: false } : sheet.value,
)

function redraw() {
  if (canvas.value && visible.value.frames.length) {
    try {
      paint(
        canvas.value,
        visible.value,
        preview.value ? undefined : region.value ? 0 : current.value,
        draft.value,
      )
    } catch (e) {
      report(e)
    }
  }
}

watch([visible, preview, current, draft, canvas], redraw, { flush: 'post' })

function commit(
  next: Frame[],
  index = current.value,
  horizontal = sheet.value.horizontal,
) {
  undo.value = [...undo.value.slice(-39), sheet.value]
  redo.value = []
  current.value = Math.max(0, Math.min(index, next.length - 1))
  sheet.value = { frames: next, horizontal }
}

function back(forward = false) {
  const from = forward ? redo : undo
  const to = forward ? undo : redo
  const last = from.value.at(-1)

  if (last) {
    to.value = [...to.value, sheet.value]
    from.value = from.value.slice(0, -1)
    sheet.value = last
    current.value = Math.max(0, Math.min(current.value, last.frames.length - 1))
  }
}

function move(i: number) {
  const list = [...frames.value]

  list.splice(i - 1, 0, list.splice(i, 1)[0])
  commit(list, i - 1)
}

function encode(sheet: Sheet) {
  const c = document.createElement('canvas')

  paint(c, sheet)
  const data = c.toDataURL('image/png').split(',')[1]

  if (!data) {
    throw Error('imageSize')
  }

  return { data, width: c.width, height: c.height }
}

async function remember(image: ReturnType<typeof encode>, original: boolean) {
  if (!policy.value || (original && policy.value !== 2)) {
    return
  }

  const { data, width, height } = image
  const row = { id: crypto.randomUUID(), width, height, original, at: Date.now() }

  await media(profile, { op: 'history', row, data })
  history.value = [row, ...history.value]
}

async function insert(f: Frame, original = true) {
  commit([...frames.value, f], frames.value.length)
  tool.value = 'arrow'
  preview.value = false

  if (original && policy.value === 2) {
    await remember(encode({ frames: [f], horizontal: false }), true)
  }
}

async function open(data: string, select = false, original = false) {
  const image = new Image()

  image.src = 'data:image/png;base64,' + data
  await image.decode()
  const frame = {
    image,
    marks: [],
    rect: { x: 0, y: 0, w: image.width, h: image.height },
  }

  zoom.value = 100

  if (select) {
    preview.value = false
    region.value = frame
  } else {
    await insert(frame, original)
  }
}

function capture() {
  return run(async () => {
    try {
      const data = await media<string>(profile, {
        op: 'capture',
        target: mode.value,
        id: selected.value,
        delay: delay.value,
      })

      await open(data, mode.value === 'region', true)
    } catch (e) {
      throw (
        w(
          'Не удалось получить снимок. Проверьте разрешение на захват и выбранное окно. ',
          'Capture failed. Check screen permissions and the selected window. ',
        ) + String(e)
      )
    }
  })
}

function point(e: PointerEvent, f: Frame) {
  const b = canvas.value!.getBoundingClientRect()

  return {
    x:
      f.rect.x +
      Math.max(0, Math.min(f.rect.w, ((e.clientX - b.left) * f.rect.w) / b.width)),
    y:
      f.rect.y +
      Math.max(0, Math.min(f.rect.h, ((e.clientY - b.top) * f.rect.h) / b.height)),
  }
}

function start(e: PointerEvent) {
  if (!region.value && tool.value === 'text' && !label.value.trim()) {
    report(w('Введите текст подписи.', 'Enter a caption first.'))

    return
  }

  if (preview.value || e.button !== 0) {
    return
  }

  canvas.value!.setPointerCapture(e.pointerId)
  const p = point(e, region.value ?? frames.value[current.value])
  const kind = region.value ? 'crop' : tool.value
  const n =
    1 +
    frames.value.reduce(
      (sum, f) => sum + f.marks.filter((m) => m.kind === 'step').length,
      0,
    )

  draft.value = {
    kind,
    start: p,
    end: p,
    size: size.value,
    color: kind === 'cover' ? '#16181d' : color.value,
    label: kind === 'step' ? String(n) : label.value,
  }
}

function drag(e: PointerEvent) {
  if (draft.value) {
    draft.value = {
      ...draft.value,
      end: point(e, region.value ?? frames.value[current.value]),
    }
  }
}

function finish(e: PointerEvent) {
  drag(e)
  const m = draft.value

  draft.value = undefined

  if (!m) {
    return
  }

  const f = region.value ?? frames.value[current.value]
  const rect = rectangle(m.start, m.end)

  if (m.kind === 'crop' && (rect.w < 2 || rect.h < 2)) {
    return
  }

  if (region.value) {
    region.value = undefined

    return insert({ ...f, rect }).catch(report)
  }

  const edited = m.kind === 'crop' ? { ...f, rect } : { ...f, marks: [...f.marks, m] }

  commit(frames.value.map((x, i) => (i === current.value ? edited : x)))
}

function output(action: 'copy' | 'save' | 'pin') {
  return run(async () => {
    const image = encode(sheet.value)

    if (action === 'pin') {
      await auxiliary('pin-' + crypto.randomUUID(), {
        image: 'data:image/png;base64,' + image.data,
      })
    } else {
      const ok = await media<boolean>(profile, { op: 'image', action, data: image.data })

      if (!ok) {
        return
      }

      if (action === 'copy') {
        notice.value = l('copied')
      }
    }

    await remember(image, false)
  })
}

useEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    region.value = undefined
    draft.value = undefined
    preview.value = false
  }

  if (
    !region.value &&
    (e.ctrlKey || e.metaKey) &&
    e.code === 'KeyZ' &&
    !(e.target instanceof HTMLInputElement)
  ) {
    e.preventDefault()
    back(e.shiftKey)
  }
})

function selectFrame(i: number) {
  current.value = i
  preview.value = false
}

function stitch() {
  commit(frames.value, current.value, !sheet.value.horizontal)
  preview.value = true
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button v-if="frames.length && !region" @click="commit([])">
        {{ w('Новый лист', 'New sheet') }}
      </button>
    </template>
    <div v-if="!region" class="line">
      <AppSelect v-model="mode" :options="kinds" />
      <AppSelect class="grow" v-model="selected" :options="options" />
      <button :title="w('Обновить', 'Refresh')" @click="refresh().catch(report)">
        ↻
      </button>
      <AppSelect
        v-model="delay"
        :options="
          [0, 2, 3, 5, 10].map((v) => ({
            value: v,
            label: v ? v + w(' с', ' s') : w('Без задержки', 'No delay'),
          }))
        "
      />
      <button class="primary" :disabled="!options.length" @click="capture">
        <Camera :size="17" />
        {{
          frames.length ? w('Добавить кадр', 'Add frame') : w('Сделать снимок', 'Capture')
        }}
      </button>
    </div>
    <section v-if="!visible.frames.length" class="panel blank">
      <Camera :size="42" stroke-width="1.3" />
      <h2>{{ w('Выберите источник снимка', 'Choose a capture source') }}</h2>
      <p class="hint">
        {{
          w(
            'Здесь появится холст для разметки и склейки кадров.',
            'Your canvas for annotations and stitching will appear here.',
          )
        }}
      </p>
    </section>
    <section v-else class="panel" data-quiet>
      <div v-if="region" class="line">
        <strong class="grow">
          {{ w('Выделите область мышью', 'Drag to select a region') }}
        </strong>
        <button @click="region = undefined">Esc</button>
      </div>
      <template v-else>
        <div class="line">
          <button class="primary" @click="output('copy')">
            <Clipboard :size="16" />
            {{ l('copy') }}
          </button>
          <button @click="output('save')">
            <Download :size="16" />
            PNG
          </button>
          <button @click="output('pin')">
            <Pin :size="16" />
            {{ w('Закрепить', 'Pin') }}
          </button>
          <button @click="preview = !preview">
            <component :is="preview ? PenLine : Eye" :size="16" />
            {{ preview ? w('Редактировать', 'Edit') : w('Итог', 'Preview') }}
          </button>
          <button :disabled="!undo.length" @click="back()"><Undo2 :size="16" /></button>
          <button :disabled="!redo.length" @click="back(true)">
            <Redo2 :size="16" />
          </button>
        </div>
        <div class="line" v-if="!preview">
          <button
            v-for="(kind, i) in tools"
            :key="kind"
            :aria-pressed="tool === kind"
            :title="names[i]"
            @click="tool = kind"
          >
            <component
              :is="[Crop, MoveUpRight, Square, Type, Highlighter, ListOrdered, Shield][i]"
              :size="17"
            />
          </button>
          <small>{{ names[tools.indexOf(tool)] }}</small>
          <input v-if="tool === 'text'" v-model="label" :placeholder="names[3]" />
          <template v-if="tool !== 'cover' && tool !== 'crop'">
            <input v-model="color" type="color" />
            <input type="range" min="1" max="18" v-model.number="size" />
          </template>
        </div>
      </template>
      <div class="viewport">
        <canvas
          ref="canvas"
          :style="{ width: zoom + '%', maxWidth: 'none' }"
          @pointerdown="start"
          @pointermove="drag"
          @pointerup="finish"
          @pointercancel="draft = undefined"
        />
      </div>
      <div class="line">
        <input type="range" min="25" max="400" v-model.number="zoom" />
        {{ zoom }}%
        <template v-if="!region">
          <button
            v-for="(f, i) in frames"
            :key="i"
            :aria-pressed="i === current && !preview"
            @click="selectFrame(i)"
          >
            {{ i + 1 }} · {{ f.rect.w }}×{{ f.rect.h }}
          </button>
          <button :disabled="!current" @click="move(current)">←</button>
          <button @click="commit(frames.filter((_, i) => i !== current))">
            <Trash2 :size="15" />
          </button>
          <button v-if="frames.length > 1" @click="stitch">
            {{
              sheet.horizontal
                ? w('↔ Горизонтально', '↔ Horizontal')
                : w('↕ Вертикально', '↕ Vertical')
            }}
          </button>
        </template>
      </div>
    </section>
    <div v-if="!region && undo.length && !frames.length" class="line">
      <button @click="back()">
        <Undo2 :size="16" />
        {{ w('Вернуть', 'Undo') }}
      </button>
    </div>
    <details class="panel">
      <summary>
        {{ w('История и настройки', 'History and settings') }} · {{ history.length }}
      </summary>
      <div class="line mt-4">
        <AppSelect
          v-model="policy"
          :options="
            w(
              'Не сохранять|Только готовые копии|Оригиналы и копии',
              'Off|Finished copies only|Originals and copies',
            )
              .split('|')
              .map((label, value) => ({ label, value }))
          "
        />
        <input v-model="key" placeholder="Control+Alt+S" />
        <button @click="registerKey(shortcut, key)">
          {{ w('Назначить клавиши', 'Set shortcut') }}
        </button>
      </div>
      <p class="hint" v-if="policy === 2">
        {{
          w(
            'Оригиналы содержат все данные до маскирования.',
            'Originals contain the data before redaction.',
          )
        }}
      </p>
      <div class="line row" v-for="h in history" :key="h.id">
        <button
          class="grow"
          @click="
            run(async () => open(await media<string>(profile, { op: 'read', id: h.id })))
          "
        >
          {{ h.original ? w('Оригинал', 'Original') : w('Копия', 'Copy') }} ·
          {{ new Date(h.at).toLocaleString() }} · {{ h.width }}×{{ h.height }}
        </button>
        <button
          @click="
            confirmRemove(async () => {
              await media(profile, { op: 'delete', kind: 'screen', id: h.id })
              await load()
            })
          "
        >
          {{ l('remove') }}
        </button>
      </div>
    </details>
  </ToolPage>
</template>

<style scoped>
.viewport {
  background: repeating-conic-gradient(var(--muted) 0% 25%, var(--background) 0% 50%)
    0/24px 24px;
  overflow: auto;
  max-height: 62vh;
  border-radius: 8px;
}
canvas {
  touch-action: none;
  cursor: crosshair;
  margin: auto;
}
.blank {
  align-items: center;
  justify-content: center;
  min-height: 290px;
  text-align: center;
}
summary {
  cursor: pointer;
}
</style>
