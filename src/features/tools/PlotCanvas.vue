<script setup lang="ts">
import { computed, ref, watchEffect, watch } from 'vue'
import { useElementSize } from '@vueuse/core'
import { session } from '@/features/profiles/session'
import { useI18n } from 'vue-i18n'

const props = defineProps<{
  curves: { visible: boolean; color: string }[]
  lines: (((x: number) => number) | null)[]
  range?: { from: number; to: number; min: number; max: number }
}>()
const { t } = useI18n()
const canvas = ref<HTMLCanvasElement>()
const { width, height } = useElementSize(canvas)

const scale = ref(44)
const cx = ref(0)
const cy = ref(0)
const coords = ref('')

const sx = computed(() =>
  props.range
    ? (((width.value * 0.9) / (props.range.to - props.range.from)) * scale.value) / 44
    : scale.value,
)
const sy = computed(() =>
  props.range
    ? (((height.value * 0.8) / (props.range.max - props.range.min || 2)) * scale.value) /
      44
    : scale.value,
)

watch(() => props.range, resetView, { immediate: true })
defineExpose({ canvas })

function zoom(k: number) {
  scale.value = Math.max(0.005, Math.min(1e5, scale.value * k))
}

function move(e: PointerEvent) {
  if (canvas.value?.hasPointerCapture(e.pointerId)) {
    cx.value -= e.movementX / sx.value
    cy.value += e.movementY / sy.value
  }

  coords.value =
    'x = ' +
    (cx.value + (e.offsetX - width.value / 2) / sx.value).toFixed(4) +
    '   y = ' +
    (cy.value - (e.offsetY - height.value / 2) / sy.value).toFixed(4)
}

watchEffect(() => {
  const el = canvas.value
  const w = width.value
  const h = height.value

  if (!el || !w || !h) {
    return
  }

  const d = devicePixelRatio

  el.width = w * d
  el.height = h * d
  const ctx = el.getContext('2d')!

  ctx.scale(d, d)
  const dark = session.value.settings.theme === 'dark'

  ctx.fillStyle = dark ? '#191b20' : '#ffffff'
  ctx.fillRect(0, 0, w, h)
  const ox = w / 2 - cx.value * sx.value
  const oy = h / 2 + cy.value * sy.value

  ctx.font = '11px Inter Variable, sans-serif'

  for (const vertical of [true, false]) {
    const s = vertical ? sx.value : sy.value
    const raw = 60 / s
    const base = 10 ** Math.floor(Math.log10(raw))
    const step = [1, 2, 5, 10].find((a) => a * base >= raw)! * base
    const origin = vertical ? ox : oy
    const delta = step * s
    const start = Math.ceil(-origin / delta)
    const count = Math.ceil((vertical ? w : h) / delta)

    for (let i = 0; i <= count; i++) {
      const index = start + i
      const p = origin + index * delta

      ctx.strokeStyle = index === 0 ? '#8892a4' : dark ? '#333640' : '#e7ebf1'
      ctx.beginPath()
      ctx.moveTo(vertical ? p : 0, vertical ? 0 : p)
      ctx.lineTo(vertical ? p : w, vertical ? h : p)
      ctx.stroke()
      ctx.fillStyle = dark ? '#b8c2d0' : '#586779'

      if (index || vertical) {
        ctx.fillText(
          String(Number((index * step * (vertical ? 1 : -1)).toPrecision(8))),
          vertical ? p + 3 : Math.max(4, Math.min(ox + 5, w - 55)),
          vertical ? Math.max(14, Math.min(oy + 15, h - 5)) : p - 4,
        )
      }
    }
  }

  props.lines.forEach((fn, i) => {
    const curve = props.curves[i]

    if (!curve.visible || !fn) {
      return
    }

    ctx.lineWidth = 2
    ctx.strokeStyle = curve.color
    ctx.beginPath()
    let previous = NaN

    for (let x = 0; x <= w; x += 0.5) {
      const y = oy - fn((x - ox) / sx.value) * sy.value

      if (Number.isFinite(y) && Math.abs(y) < h * 10) {
        if (Number.isFinite(previous) && Math.abs(y - previous) < h) {
          ctx.lineTo(x, y)
        } else {
          ctx.moveTo(x, y)
        }
      }

      previous = Math.abs(y) < h * 10 ? y : NaN
    }

    ctx.stroke()
  })
})

function resetView() {
  scale.value = 44
  cx.value = props.range ? (props.range.from + props.range.to) / 2 : 0
  cy.value = props.range ? (props.range.min + props.range.max) / 2 : 0
}
</script>

<template>
  <div class="stack">
    <div class="line flex items-center gap-2 flex-wrap">
      <button @click="zoom(0.8)">−</button>
      <button @click="resetView">
        {{ t('kit.reset') }}
      </button>
      <button @click="zoom(1.25)">+</button>
      <small>{{ coords }}</small>
    </div>
    <canvas
      ref="canvas"
      class="w-full cursor-grab touch-none rounded-xl border"
      :style="{ height: range ? '260px' : 'clamp(320px, 62vh, 800px)' }"
      @pointerdown="canvas?.setPointerCapture($event.pointerId)"
      @pointermove="move"
      @wheel.prevent="zoom($event.deltaY < 0 ? 1.12 : 1 / 1.12)"
    />
  </div>
</template>
