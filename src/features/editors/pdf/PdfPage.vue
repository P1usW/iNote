<script setup lang="ts">
import { ref, watch, shallowRef } from 'vue'
import { useIntersectionObserver } from '@vueuse/core'
import { useI18n } from 'vue-i18n'
import {
  TextLayer,
  type PDFDocumentProxy,
  type PDFPageProxy,
  type RenderTask,
} from 'pdfjs-dist/legacy/build/pdf.mjs'
import { clip, type Rect, type Selection, type Mark } from './model'

const props = defineProps<{
  pdf: PDFDocumentProxy
  page: number
  scale: number
  thumbnail?: boolean
  area?: boolean
  marks?: Mark[]
  selected?: string
  match?: { start: number; end: number }
}>()
const emit = defineEmits<{
  select: [value?: Selection]
  locate: [rect: Rect]
}>()
const { t } = useI18n()
const paper = ref<HTMLElement>()
const image = ref<HTMLElement>()
const text = ref<HTMLElement>()
const visible = ref(false)
const failed = ref(false)
const layer = shallowRef<{ spans: HTMLElement[]; offsets: number[] }>()
const found = ref<Rect[]>([])
const rubber = ref<Rect[]>([])
let anchor: { x: number; y: number } | undefined

useIntersectionObserver(
  paper,
  ([entry]) => {
    visible.value = entry.isIntersecting
  },
  { rootMargin: '350px' },
)

watch([visible, () => props.scale], async ([show, scale], _, cleanup) => {
  if (!show || !scale) {
    return
  }

  let stopped = false
  let render: RenderTask | undefined
  let words: TextLayer | undefined
  let page: PDFPageProxy | undefined

  cleanup(() => {
    stopped = true
    render?.cancel()
    words?.cancel()
    page?.cleanup()
    image.value?.replaceChildren()
    text.value?.replaceChildren()
    layer.value = undefined
  })
  failed.value = false

  try {
    page = await props.pdf.getPage(props.page)

    if (stopped) {
      return
    }

    const canvas = document.createElement('canvas')
    const viewport = page.getViewport({ scale })
    const ratio = Math.min(
      devicePixelRatio,
      Math.sqrt(12000000 / (viewport.width * viewport.height)),
      8192 / Math.max(viewport.width, viewport.height),
    )

    canvas.width = Math.max(1, Math.round(viewport.width * ratio))
    canvas.height = Math.max(1, Math.round(viewport.height * ratio))
    image.value!.replaceChildren(canvas)
    render = page.render({ canvas, viewport, transform: [ratio, 0, 0, ratio, 0, 0] })
    await render.promise

    if (stopped || props.thumbnail) {
      return
    }

    const content = await page.getTextContent()

    if (stopped) {
      return
    }

    const container = text.value!

    container.style.setProperty(
      '--total-scale-factor',
      String(viewport.scale * viewport.userUnit),
    )
    words = new TextLayer({ container, textContentSource: content, viewport })
    await words.render()

    if (!stopped) {
      let offset = 0
      const offsets: number[] = []

      for (const item of content.items) {
        if ('str' in item) {
          offsets.push(offset)
          offset += item.str.length + Number(item.hasEOL)
        }
      }

      layer.value = { spans: words.textDivs, offsets }
    }
  } catch {
    failed.value = !stopped
  }
})

watch(
  [layer, () => props.match],
  ([data, match]) => {
    found.value = []

    if (!data || !match || !paper.value) {
      return
    }

    const bounds = paper.value.getBoundingClientRect()

    for (const [i, span] of data.spans.entries()) {
      const start = data.offsets[i]
      const node = span.firstChild

      if (start >= match.end) {
        break
      }

      if (node instanceof Text && start + node.length > match.start) {
        const range = new Range()

        range.setStart(node, Math.max(match.start - start, 0))
        range.setEnd(node, Math.min(match.end - start, node.length))
        found.value.push(
          ...Array.from(range.getClientRects()).flatMap((r) => clip(bounds, r)),
        )
      }
    }

    if (found.value.length) {
      emit('locate', found.value[0])
    }
  },
  { flush: 'post' },
)

function selectText() {
  const selection = window.getSelection()

  if (
    props.area ||
    props.thumbnail ||
    !selection?.rangeCount ||
    !selection.toString().trim()
  ) {
    return
  }

  const range = selection.getRangeAt(0)

  if (!text.value?.contains(range.commonAncestorContainer)) {
    return
  }

  const bounds = paper.value!.getBoundingClientRect()
  const rects = Array.from(range.getClientRects()).flatMap((r) => clip(bounds, r))

  if (rects.length) {
    emit('select', { page: props.page, text: selection.toString(), rects })
  }
}

function start(e: PointerEvent) {
  if (props.thumbnail || e.button !== 0) {
    return
  }

  emit('select')

  if (props.area) {
    paper.value!.setPointerCapture(e.pointerId)
    anchor = { x: e.clientX, y: e.clientY }
  }
}

function drag(e: PointerEvent) {
  if (anchor) {
    rubber.value = clip(
      paper.value!.getBoundingClientRect(),
      new DOMRect(anchor.x, anchor.y, e.clientX - anchor.x, e.clientY - anchor.y),
    )
  }
}

function finish(e: PointerEvent) {
  if (anchor) {
    drag(e)
    anchor = undefined

    if (rubber.value.length && e.type === 'pointerup') {
      emit('select', { page: props.page, text: '', rects: rubber.value })
    }

    rubber.value = []
  }
}

function style(r: Rect) {
  return {
    left: r.x * 100 + '%',
    top: r.y * 100 + '%',
    width: r.width * 100 + '%',
    height: r.height * 100 + '%',
  }
}
</script>

<template>
  <div
    ref="paper"
    class="paper"
    :class="{ drawing: area }"
    @mousedown="area && $event.preventDefault()"
    @pointerdown="start"
    @pointermove="drag"
    @pointerup="finish"
    @pointercancel="finish"
    @mouseup="selectText"
    @keyup="selectText"
  >
    <div ref="image" class="image"></div>
    <div v-if="!thumbnail" ref="text" class="words"></div>
    <template v-for="m in marks" :key="m.id">
      <i
        v-for="(r, i) in m.rects"
        :key="i"
        :class="{ chosen: selected === m.id }"
        :style="{ ...style(r), background: m.color + '66', color: m.color }"
      ></i>
    </template>
    <i v-for="(r, i) in found" :key="'match' + i" class="found" :style="style(r)"></i>
    <i
      v-for="(r, i) in rubber"
      :key="'rubber' + i"
      class="drawing-box"
      :style="style(r)"
    ></i>
    <small v-if="failed">{{ t('errors.invalidDocument') }}</small>
  </div>
</template>

<style scoped>
.paper {
  position: relative;
  flex: none;
  background: white;
  box-shadow: 0 1px 5px #0002;
  color: #182337;
  isolation: isolate;
}
.image,
.image :deep(canvas) {
  width: 100%;
  height: 100%;
  display: block;
}
.words {
  position: absolute;
  inset: 0;
  transform-origin: 0 0;
  overflow: clip;
  text-align: initial;
  line-height: 1;
  letter-spacing: normal;
  word-spacing: normal;
  text-size-adjust: none;
  --scale-round-x: 1px;
  --scale-round-y: 1px;
  --text-scale-factor: calc(var(--total-scale-factor) * var(--min-font-size));
}
.words[data-main-rotation='90'] {
  transform: rotate(90deg) translateY(-100%);
}
.words[data-main-rotation='180'] {
  transform: rotate(180deg) translate(-100%, -100%);
}
.words[data-main-rotation='270'] {
  transform: rotate(270deg) translateX(-100%);
}
.words :deep(:is(span, br)) {
  color: transparent;
  position: absolute;
  white-space: pre;
  cursor: text;
  transform-origin: 0 0;
  -webkit-user-select: text;
  user-select: text;
  font-size: calc(var(--text-scale-factor) * var(--font-height));
  transform: rotate(var(--rotate, 0deg)) scaleX(var(--scale-x, 1))
    scale(calc(1 / var(--min-font-size)));
}
.words :deep(::selection) {
  background: #549bff66;
  color: transparent;
}
.drawing {
  cursor: crosshair;
  touch-action: none;
  user-select: none;
}
.drawing .words {
  pointer-events: none;
}
i {
  position: absolute;
  pointer-events: none;
  mix-blend-mode: multiply;
}
.chosen {
  outline: 2px solid currentColor;
  box-shadow: 0 0 0 3px #344555;
}
.found {
  background: #ff993780;
  outline: 1px solid #ef7c00;
}
.drawing-box {
  background: #3d85f633;
  outline: 1px solid #3d85f6;
}
small {
  position: absolute;
  inset: 10px;
}
</style>
