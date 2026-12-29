<script setup lang="ts">
import { ownDocument } from '../useDocument'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, nextTick, ref, watch } from 'vue'
import { useEventListener, useElementSize } from '@vueuse/core'
import { words as w } from '@/i18n'
import { report } from '@/ui/feedback'
import { useStudio, id, linkTargets, openLinked, move } from './studio'
import {
  shape,
  bounds,
  duplicateShapes,
  type Artwork,
  type Shape,
  type ShapeKind,
  type Slide,
} from './artModel'
import { exportArt, imageData, svgSource } from './media'
import { copyShapes, pastedShapes } from './artClipboard'
import ArtShape from './ArtShape.vue'

const docSession = ownDocument()
const files = linkTargets(docSession.uid)

const props = defineProps<{ initial: string; slides?: boolean }>()
const emit = defineEmits<{ change: [content: string] }>()
const { model, read, travel, beginStep } = useStudio<Artwork>(props.initial, emit)

defineExpose({ read })
const page = ref(0)
const slide = computed(() => model.value.slides?.[page.value] ?? model.value.slides?.[0])
const objects = computed(() => (props.slides ? slide.value.objects : model.value.objects))
const selected = ref<string[]>([])
const items = computed(() => objects.value.filter((o) => selected.value.includes(o.id)))
const item = computed(() => items.value.at(-1))
const shell = ref<HTMLElement>()
const board = ref<SVGSVGElement>()
const marquee = ref<{ x: number; y: number; width: number; height: number }>()
const drawing = computed(() => mode.value === 'pen' || mode.value === 'marker')
const holder = ref<HTMLDivElement>()
const picker = ref<HTMLInputElement>()
const { width, height } = useElementSize(holder)
const grid = ref(true)
const snap = ref(false)
const scale = ref(1)
const left = ref(0)
const top = ref(0)
const ink = ref('#397ba2')
const mode = ref<'select' | 'pan' | 'pen' | 'marker' | 'eraser'>('select')
const playing = ref(false)
const slideBox = computed(() => [0, 0, model.value.ratio === '4:3' ? 960 : 1280, 720])
const view = computed(() =>
  props.slides
    ? slideBox.value
    : [
        left.value,
        top.value,
        Math.max(1, width.value) / scale.value,
        Math.max(1, height.value) / scale.value,
      ],
)
const layout = ref<'blank' | 'title' | 'content'>('title')
const palette = ['#ffffff', '#172439', '#f4e9d8', '#e6f4f0']
const dark = computed(() => slide.value?.background === '#172439')
const shapes = computed<ShapeKind[]>(() =>
  props.slides
    ? ['text', 'rect', 'ellipse', 'triangle', 'line', 'arrow', 'code', 'grid']
    : ['text', 'note', 'rect', 'ellipse', 'triangle', 'line', 'arrow', 'frame', 'file'],
)
const themeColor = computed(() => (dark.value ? '#fcfcfc' : '#21334a'))

watch(page, () => {
  selected.value = []
})
watch(
  () => model.value.slides?.length,
  (len) => {
    if (len && page.value >= len) {
      page.value = len - 1
    }
  },
)

function add(kind: ShapeKind) {
  const [originX, originY, areaWidth, areaHeight] = view.value
  let x = originX + 44
  let y = originY + 42
  const columns = Math.max(1, Math.floor((areaWidth - 40) / 316))
  let slot = 0

  while (
    objects.value.some(
      (o) =>
        x < o.x + o.width + 12 &&
        x + 300 > o.x &&
        y < o.y + o.height + 12 &&
        y + 152 > o.y,
    )
  ) {
    slot++
    x = originX + 44 + (slot % columns) * 316
    y = originY + 42 + Math.floor(slot / columns) * 168

    if (y + 140 > originY + areaHeight) {
      x = originX + 60 + (objects.value.length % 7) * 25
      y = originY + 60 + (objects.value.length % 7) * 25
      break
    }
  }

  const o = shape(
    kind,
    x,
    y,
    kind === 'grid'
      ? 'A | B | C\n1 | 2 | 3'
      : kind === 'code'
        ? 'const x = 1'
        : kind === 'text' || kind === 'note'
          ? w.value.text
          : '',
  )

  if (kind === 'file') {
    o.link = files.value[0]?.uid ?? ''
    o.height = 52
  }

  if (kind === 'text') {
    o.stroke = themeColor.value
  }

  objects.value.push(o)
  selected.value = [o.id]
  mode.value = 'select'

  return objects.value.at(-1)!
}

function newSlide(copy = false) {
  const s: Slide = copy
    ? JSON.parse(JSON.stringify(slide.value))
    : { id: id(), objects: [], background: slide.value.background, notes: '' }

  s.id = id()

  if (!copy && layout.value !== 'blank') {
    const title = shape('text', 75, layout.value === 'title' ? 250 : 52, w.value.title)

    Object.assign(title, {
      width: 810,
      height: 98,
      stroke: themeColor.value,
      size: 54,
      bold: true,
    })
    const subtitle = shape('text', 75, title.y + 120, w.value.content)

    Object.assign(subtitle, { width: 800, height: 280, stroke: themeColor.value })
    s.objects.push(title, subtitle)
  }

  model.value.slides.splice(page.value + 1, 0, s)
  page.value++
}

function applyTheme(bg: string) {
  const old = themeColor.value

  slide.value.background = bg

  for (const o of objects.value) {
    if (o.kind === 'text' && o.stroke === old) {
      o.stroke = themeColor.value
    }
  }
}

function remove() {
  for (let i = objects.value.length - 1; i >= 0; i--) {
    if (selected.value.includes(objects.value[i].id)) {
      objects.value.splice(i, 1)
    }
  }

  selected.value = []
}

function duplicate(source = items.value, dx = 24, dy = 24) {
  const copies = duplicateShapes(source, dx, dy)

  beginStep()
  objects.value.push(...copies)
  selected.value = copies.map((o) => o.id)
  mode.value = 'select'
}

async function paste(file?: File) {
  if (!file) {
    return
  }

  try {
    const src = await imageData(file)
    const img = new Image()

    img.src = src
    await img.decode()

    if (!board.value) {
      return
    }

    const o = add('image')

    o.src = src
    o.width = Math.min(img.width, 460)
    o.height = (o.width * img.height) / img.width
  } catch (e) {
    report(e)
  }
}

function choose(e: Event) {
  const f = e.target as HTMLInputElement
  const file = f.files?.[0]

  f.value = ''

  return paste(file)
}

function locate(e: PointerEvent) {
  const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(
    board.value!.getScreenCTM()!.inverse(),
  )

  return { x: p.x, y: p.y }
}

let drag:
  | {
      mode: string
      start: { x: number; y: number }
      base: Shape[]
      points: number[][]
      pos: number[]
    }
  | undefined

function begin(e: PointerEvent, o?: Shape, resize = false) {
  if (
    playing.value ||
    !e.isPrimary ||
    (e.button !== 0 && (e.button !== 1 || props.slides))
  ) {
    return
  }

  const p = locate(e)

  if (e.button === 1) {
    e.preventDefault()
  }

  board.value!.setPointerCapture(e.pointerId)
  const kind = e.button === 1 ? 'pan' : mode.value

  if (kind === 'eraser' && o) {
    selected.value = [o.id]
    remove()

    return
  }

  if (kind === 'select') {
    if (o) {
      const ids = objects.value
        .filter((s) => (o.group ? s.group === o.group : s === o))
        .map((s) => s.id)

      if (e.shiftKey || e.ctrlKey || e.metaKey) {
        selected.value = selected.value.includes(o.id)
          ? selected.value.filter((i) => !ids.includes(i))
          : [...selected.value, ...ids]
      } else if (!selected.value.includes(o.id)) {
        selected.value = ids
      }
    } else if (!e.shiftKey && !e.ctrlKey && !e.metaKey) {
      selected.value = []
    }
  }

  if (kind === 'pen' || kind === 'marker') {
    const line = add(kind)

    mode.value = kind
    Object.assign(line, {
      x: p.x,
      y: p.y,
      width: 1,
      height: 1,
      view: '0 0 1 1',
      stroke: ink.value,
      points: '0,0 1,1',
      size: kind === 'marker' ? 18 : 3,
    })
  }

  drag = {
    mode:
      resize && kind === 'select'
        ? 'resize'
        : kind === 'select' && !o && !props.slides
          ? 'box'
          : kind,
    start: p,
    base: items.value.map((s) => ({ ...s })),
    points: [[p.x, p.y]],
    pos: [e.clientX, e.clientY, left.value, top.value],
  }
}

function motion(e: PointerEvent) {
  if (!drag || !e.buttons) {
    return
  }

  const p = locate(e)
  const dx = p.x - drag.start.x
  const dy = p.y - drag.start.y
  const round = (n: number) => (snap.value ? Math.round(n / 20) * 20 : Math.round(n))

  if (drag.mode === 'pan') {
    left.value = drag.pos[2] + (drag.pos[0] - e.clientX) / scale.value
    top.value = drag.pos[3] + (drag.pos[1] - e.clientY) / scale.value
  } else if (drag.mode === 'box') {
    if (Math.hypot(dx, dy) * scale.value < 4) {
      return
    }

    const x = Math.min(drag.start.x, p.x)
    const y = Math.min(drag.start.y, p.y)
    const width = Math.abs(dx)
    const height = Math.abs(dy)

    marquee.value = { x, y, width, height }
    const ids = new Set(drag.base.map((o) => o.id))
    const groups = new Set<string>()

    for (const o of objects.value) {
      const [a, b, w, h] = bounds([o], 0)

      if (a >= x && b >= y && a + w <= x + width && b + h <= y + height) {
        ids.add(o.id)

        if (o.group) {
          groups.add(o.group)
        }
      }
    }

    selected.value = objects.value
      .filter((o) => ids.has(o.id) || groups.has(o.group))
      .map((o) => o.id)
  } else if (drag.mode === 'select' || drag.mode === 'resize') {
    for (const base of drag.base) {
      const obj = objects.value.find((o) => o.id === base.id)!

      if (drag.mode === 'select') {
        obj.x = round(base.x + dx)
        obj.y = round(base.y + dy)
      } else {
        obj.width = Math.max(2, round(base.width + dx))
        obj.height = Math.max(2, round(base.height + dy))
      }
    }
  } else if (item.value && (drag.mode === 'pen' || drag.mode === 'marker')) {
    const o = item.value

    drag.points.push([Math.round(p.x), Math.round(p.y)])
    const right = Math.max(o.x + o.width, p.x)
    const bottom = Math.max(o.y + o.height, p.y)

    o.x = Math.min(p.x, o.x)
    o.y = Math.min(p.y, o.y)
    o.width = right - o.x
    o.height = bottom - o.y
    o.view = [o.x, o.y, o.width, o.height].join(' ')
    const point = drag.points.at(-1)!

    o.points =
      drag.points.length === 2
        ? drag.points.map((a) => a.join(',')).join(' ')
        : o.points + ' ' + point.join(',')
  }
}

function endDrag() {
  if (drag?.mode === 'pen' || drag?.mode === 'marker') {
    selected.value = []
  }

  drag = undefined
  marquee.value = undefined
}

function scroll(e: WheelEvent) {
  if (props.slides || drag) {
    return
  }

  if (e.ctrlKey) {
    const rect = board.value!.getBoundingClientRect()
    const factor = e.deltaMode === 1 ? 0.05 : e.deltaMode ? 1 : 0.002

    zoom(2 ** (-e.deltaY * factor), e.clientX - rect.left, e.clientY - rect.top)

    return
  }

  const speed = ((e.deltaMode === 1 ? 20 : 1) * 0.5) / scale.value

  left.value += (e.shiftKey ? e.deltaY || e.deltaX : e.deltaX) * speed
  top.value += (e.shiftKey ? 0 : e.deltaY) * speed
}

function zoom(factor: number, x = width.value / 2, y = height.value / 2) {
  if (props.slides) {
    return
  }

  const old = scale.value

  scale.value = Math.max(0.08, Math.min(5, old * factor))
  left.value += x * (1 / old - 1 / scale.value)
  top.value += y * (1 / old - 1 / scale.value)
}

function fit() {
  const [x, y, a, b] = bounds(objects.value)

  left.value = x
  top.value = y
  scale.value = Math.min(width.value / a, height.value / b, 2)
}

async function save(format: string) {
  const pages: string[] = []
  const old = page.value
  const selection = selected.value

  if (props.slides && format === 'pdf') {
    for (let i = 0; i < model.value.slides.length; i++) {
      page.value = i
      await nextTick()
      pages.push(svgSource(board.value!, slideBox.value))
    }

    page.value = old
    await nextTick()
    selected.value = selection
  } else {
    pages.push(
      svgSource(
        board.value!,
        props.slides ? slideBox.value : bounds(objects.value),
        !props.slides,
      ),
    )
  }

  return exportArt(props.slides ? 'slides' : 'canvas', format, pages)
}

async function play() {
  selected.value = []
  playing.value = true
  await nextTick()
  await holder.value?.requestFullscreen?.().catch(() => {})
}

async function leave() {
  playing.value = false

  if (document.fullscreenElement) {
    await document.exitFullscreen().catch(report)
  }
}

function next(step: number) {
  page.value = Math.max(0, Math.min(model.value.slides.length - 1, page.value + step))
}

useEventListener(document, 'fullscreenchange', () => {
  if (!document.fullscreenElement) {
    playing.value = false
  }
})

function inWorkspace(e: Event) {
  // Chromium may target a previous text selection instead of the focused canvas on paste.
  const target = e.type === 'paste' ? document.activeElement : e.target

  return (
    !e.defaultPrevented &&
    target instanceof Element &&
    (target === document.body || shell.value?.contains(target)) &&
    !target.closest(
      'input, textarea, [role=combobox], [role=listbox], [contenteditable=true], [role=menu], [role=dialog]',
    )
  )
}

let lastPaste: Shape[] | undefined
let pasteCount = 0

useEventListener(window, 'paste', (e) => {
  if (!docSession.focused.value) {
    return
  }

  if (playing.value || drag || !inWorkspace(e)) {
    return
  }

  const file = e.clipboardData?.files[0]

  if (file) {
    e.preventDefault()

    return paste(file)
  }

  const source = !props.slides && pastedShapes(e.clipboardData)

  if (source) {
    e.preventDefault()
    pasteCount = lastPaste === source ? pasteCount + 1 : 1
    lastPaste = source
    const [x, y] = bounds(source, 0)
    const offset = (24 * pasteCount) / scale.value

    duplicate(
      source,
      (x < left.value || x > left.value + view.value[2] ? left.value - x : 0) + offset,
      (y < top.value || y > top.value + view.value[3] ? top.value - y : 0) + offset,
    )
  }
})

useEventListener(window, 'blur', endDrag)
useEventListener(window, 'keydown', (e) => {
  if (!docSession.focused.value) {
    return
  }

  if (playing.value) {
    if (e.key === 'Escape') {
      return leave()
    }

    if (['ArrowRight', 'ArrowDown', ' '].includes(e.key)) {
      next(1)
    }

    if (['ArrowLeft', 'ArrowUp'].includes(e.key)) {
      next(-1)
    }

    return
  }

  if (e.isComposing || e.altKey || !inWorkspace(e) || drag) {
    return
  }

  const command = e.ctrlKey || e.metaKey

  if (command && e.code === 'KeyZ') {
    e.preventDefault()
    travel(e.shiftKey)
  } else if (command && !e.shiftKey && e.code === 'KeyD') {
    e.preventDefault()
    duplicate()
  } else if (!command && !e.shiftKey && (e.key === 'Delete' || e.key === 'Backspace')) {
    e.preventDefault()
    beginStep()
    remove()
  } else if (!props.slides && !e.shiftKey) {
    if (command && e.code === 'KeyA') {
      e.preventDefault()
      mode.value = 'select'
      selected.value = objects.value.map((o) => o.id)
    } else if (command && ['KeyC', 'KeyX'].includes(e.code) && items.value.length) {
      e.preventDefault()
      const written = copyShapes(items.value)

      if (e.code === 'KeyX') {
        beginStep()
        remove()
      }

      return written
    } else if (!command && e.key === 'Escape') {
      mode.value = 'select'
      selected.value = []
    } else if (
      !command &&
      ['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight'].includes(e.key)
    ) {
      e.preventDefault()
      const step = 32 / scale.value

      left.value += e.key === 'ArrowLeft' ? -step : e.key === 'ArrowRight' ? step : 0
      top.value += e.key === 'ArrowUp' ? -step : e.key === 'ArrowDown' ? step : 0
    }
  }
})

function group(on: boolean) {
  const g = on ? id() : ''

  for (const o of items.value) {
    o.group = g
  }
}
</script>

<template>
  <div ref="shell" class="studio" @pointerdown.capture="beginStep">
    <div class="bar">
      <template v-if="slides">
        <AppSelect
          v-model="layout"
          :options="
            (['title', 'content', 'blank'] as const).map((value) => ({
              value,
              label: w[value],
            }))
          "
        />
        <button @click="newSlide()">+ {{ w.slide }}</button>
        <AppSelect v-model="model.ratio" :options="['16:9', '4:3']" />
        <button class="active" @click="play">▶ {{ w.show }}</button>
      </template>
      <template v-else>
        <button
          v-for="m in ['select', 'pan', 'pen', 'marker', 'eraser'] as const"
          :key="m"
          :aria-pressed="mode === m"
          :title="w.canvasControls"
          @click="mode = m"
        >
          {{ w[m] }}
        </button>
        <input v-model="ink" type="color" :aria-label="w.color" />
        <label>
          <input v-model="grid" type="checkbox" />
          {{ w.grid }}
        </label>
        <label>
          <input v-model="snap" type="checkbox" />
          {{ w.snap }}
        </label>
        <button @click="zoom(0.8)">−</button>
        {{ Math.round(scale * 100) }}%
        <button @click="zoom(1.25)">+</button>
        <button @click="fit">{{ w.fit }}</button>
      </template>
      <span class="spacer" />
      <button @click="travel()">↶</button>
      <button @click="travel(true)">↷</button>
      <button @click="save('png')">PNG</button>
      <button @click="save(slides ? 'pdf' : 'svg')">{{ slides ? 'PDF' : 'SVG' }}</button>
    </div>
    <div class="bar">
      <button v-for="k in shapes" :key="k" @click="add(k)">
        {{ k === 'note' ? w.sticky : k === 'grid' ? w.table : w[k] }}
      </button>
      <input
        ref="picker"
        hidden
        type="file"
        accept="image/png,image/jpeg,image/webp"
        @change="choose"
      />
      <button @click="picker?.click()">+ {{ w.image }}</button>
    </div>
    <div class="area">
      <aside v-if="slides" class="rail slides">
        <button
          v-for="(s, i) in model.slides"
          :key="s.id"
          class="preview"
          :aria-pressed="page === i"
          @click="page = i"
        >
          {{ i + 1 }}
          <svg
            :viewBox="slideBox.join(' ')"
            :style="{ background: s.background, width: '100%' }"
          >
            <ArtShape v-for="o in s.objects" :key="o.id" :o="o" />
          </svg>
        </button>
        <button @click="newSlide(true)">{{ w.duplicate }}</button>
        <div class="group-row">
          <button
            :disabled="page === 0"
            @click="
              () => {
                move(model.slides, page, -1)
                page--
              }
            "
          >
            ↑
          </button>
          <button
            :disabled="page === model.slides.length - 1"
            @click="
              () => {
                move(model.slides, page, 1)
                page++
              }
            "
          >
            ↓
          </button>
          <button
            :disabled="model.slides.length <= 1"
            @click="model.slides.splice(page, 1)"
          >
            ×
          </button>
        </div>
      </aside>
      <div
        ref="holder"
        class="viewport surface"
        :class="{ playing }"
        :style="
          !slides && grid
            ? {
                backgroundImage: 'radial-gradient(var(--border) 1px, transparent 1px)',
                backgroundSize: 20 * scale + 'px ' + 20 * scale + 'px',
                backgroundPosition: -left * scale + 'px ' + -top * scale + 'px',
              }
            : {}
        "
        @wheel.prevent.stop="scroll"
      >
        <svg
          ref="board"
          class="art"
          :viewBox="view.join(' ')"
          width="100%"
          height="100%"
          font-family="Inter,sans-serif"
          @pointerdown="begin($event)"
          @pointermove="motion"
          @pointerup="endDrag"
          @pointercancel="endDrag"
          @lostpointercapture="endDrag"
          @click="playing && next(1)"
        >
          <rect v-if="slides" width="100%" height="100%" :fill="slide.background" />
          <g
            v-for="o in objects"
            :key="o.id"
            @pointerdown.stop="begin($event, o)"
            @dblclick="o.link && openLinked(o.link)"
          >
            <ArtShape :o="o" />
            <g
              v-if="!playing && !drawing"
              data-ui
              :transform="
                'rotate(' +
                o.angle +
                ' ' +
                (o.x + o.width / 2) +
                ' ' +
                (o.y + o.height / 2) +
                ')'
              "
            >
              <rect
                :x="o.x"
                :y="o.y"
                :width="o.width"
                :height="o.height"
                :fill="o.kind === 'frame' ? 'none' : 'transparent'"
                :stroke="selected.includes(o.id) ? '#4587dd' : 'transparent'"
                stroke-width="2"
                cursor="move"
              />
              <rect
                v-if="selected.includes(o.id)"
                :x="o.x + o.width - 6"
                :y="o.y + o.height - 6"
                width="13"
                height="13"
                fill="#4384ce"
                cursor="nwse-resize"
                @pointerdown.stop="begin($event, o, true)"
              />
            </g>
          </g>
          <rect
            v-if="marquee"
            data-ui
            v-bind="marquee"
            fill="#4384ce22"
            stroke="#4384ce"
            vector-effect="non-scaling-stroke"
            pointer-events="none"
          />
        </svg>
        <button v-if="playing" class="exit" @click="leave">×</button>
      </div>
      <aside v-if="slides || (item && !drawing)" class="rail">
        <template v-if="item">
          <div class="group-row">
            <button @click="duplicate()">{{ w.duplicate }}</button>
            <button @click="remove">{{ w.remove }}</button>
          </div>
          <template v-if="item.kind === 'file'">
            <AppSelect
              v-model="item.link"
              :options="files.map((f) => ({ value: f.uid, label: f.title }))"
            />
            <button @click="openLinked(item.link)">{{ w.open }}</button>
          </template>
          <label
            v-else-if="!['image', 'pen', 'marker', 'arrow', 'line'].includes(item.kind)"
          >
            {{ item.kind === 'grid' ? w.lines : w.text }}
            <textarea v-model="item.text" />
          </label>
          <div class="group-row">
            <label>
              {{ w.stroke }}
              <input v-model="item.stroke" type="color" />
            </label>
            <label>
              {{ w.fill }}
              <input
                :value="item.fill === 'none' ? '#ffffff' : item.fill"
                type="color"
                @input="item.fill = ($event.target as HTMLInputElement).value"
              />
            </label>
          </div>
          <div class="group-row">
            <label v-for="key in ['width', 'height'] as const" :key="key">
              {{ w[key] }}
              <input
                type="number"
                style="width: 82px"
                min="1"
                max="20000"
                :value="Math.round(item[key])"
                @change="
                  item[key] = Math.max(
                    1,
                    Math.min(20000, Number(($event.target as HTMLInputElement).value)),
                  )
                "
              />
            </label>
          </div>
          <label>
            {{ w.size }} {{ item.size }}
            <input v-model.number="item.size" type="range" min="1" max="110" />
          </label>
          <label>
            <input v-model="item.bold" type="checkbox" />
            {{ w.bold }}
          </label>
          <label>
            {{ w.rotate }} {{ item.angle }}°
            <input v-model.number="item.angle" type="range" min="-180" max="180" />
          </label>
          <div class="group-row">
            <button @click="move(objects, objects.indexOf(item), -1)">
              {{ w.behind }}
            </button>
            <button @click="move(objects, objects.indexOf(item), 1)">
              {{ w.front }}
            </button>
          </div>
          <button v-if="items.length > 1" @click="group(!item.group)">
            {{ item.group ? w.ungroup : w.group }}
          </button>
        </template>
        <template v-if="slides">
          <strong>{{ w.theme }}</strong>
          <div class="group-row">
            <button
              v-for="bg in palette"
              :key="bg"
              :title="bg"
              :style="{ background: bg, width: '29px' }"
              @click="applyTheme(bg)"
            />
          </div>
          <label>
            {{ w.background }}
            <input v-model="slide.background" type="color" />
          </label>
          <label>
            {{ w.speaker }}
            <textarea v-model="slide.notes" />
          </label>
        </template>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.surface {
  overflow: hidden;
}
.slides {
  width: 15%;
  border-right: 1px solid var(--border);
}
.preview {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 64px;
  flex-shrink: 0;
}
.playing {
  position: fixed;
  inset: 0;
  z-index: 90;
  background: black;
}
.exit {
  position: absolute;
  top: 15px;
  right: 15px;
  opacity: 0.5;
}
</style>
