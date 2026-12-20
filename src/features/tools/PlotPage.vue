<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref, watchEffect } from 'vue'
import { useElementSize } from '@vueuse/core'
import { session } from '@/features/profiles/session'
import ToolPage from './ToolPage.vue'
import { parseFormula } from './plotModel'
import { useKit } from './kit'

const { l, download } = useKit()
const colors = ['#4285ee', '#ec7156', '#24aa78', '#ae71ee', '#e7ab20']
const curves = ref(
  ['sin(x)', 'cos(x)'].map((expr, i) => ({ expr, color: colors[i], visible: true })),
)
const canvas = ref<HTMLCanvasElement>()
const { width, height } = useElementSize(canvas)
const degrees = ref(false)
const scale = ref(44)
const cx = ref(0)
const cy = ref(0)
const coords = ref('')
const lines = computed(() =>
  curves.value.map((c) => {
    try {
      return parseFormula(c.expr, degrees.value)
    } catch {
      return null
    }
  }),
)

function zoom(k: number) {
  scale.value = Math.max(0.005, Math.min(1e5, scale.value * k))
}

function move(e: PointerEvent) {
  if (canvas.value?.hasPointerCapture(e.pointerId)) {
    cx.value -= e.movementX / scale.value
    cy.value += e.movementY / scale.value
  }

  coords.value =
    'x = ' +
    (cx.value + (e.offsetX - width.value / 2) / scale.value).toFixed(4) +
    '   y = ' +
    (cy.value - (e.offsetY - height.value / 2) / scale.value).toFixed(4)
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
  const s = scale.value
  const ox = w / 2 - cx.value * s
  const oy = h / 2 + cy.value * s
  const raw = 60 / s
  const base = 10 ** Math.floor(Math.log10(raw))
  const step = [1, 2, 5, 10].find((a) => a * base >= raw)! * base

  ctx.font = '11px Inter Variable, sans-serif'

  for (const vertical of [true, false]) {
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

  lines.value.forEach((fn, i) => {
    const curve = curves.value[i]

    if (!curve.visible || !fn) {
      return
    }

    ctx.lineWidth = 2
    ctx.strokeStyle = curve.color
    ctx.beginPath()
    let previous = NaN

    for (let x = 0; x <= w; x += 0.5) {
      const y = oy - fn((x - ox) / s) * s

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

function save() {
  canvas.value?.toBlob((blob) => {
    if (blob) {
      return download('graph.png', blob)
    }
  })
}

function resetView() {
  scale.value = 44
  cx.value = cy.value = 0
}
</script>

<template>
  <ToolPage>
    <template #actions><button @click="save">PNG</button></template>
    <div class="columns aside-grid">
      <div class="stack">
        <div v-for="(c, i) in curves" :key="i" class="panel">
          <div class="line">
            <input type="checkbox" v-model="c.visible" :aria-label="l('show')" />
            <input type="color" v-model="c.color" :aria-label="l('color')" />
            <button
              class="ml-auto"
              @click="curves.splice(i, 1)"
              :aria-label="l('remove')"
            >
              ×
            </button>
          </div>
          <label>
            y =
            <input v-model="c.expr" class="code" spellcheck="false" />
          </label>
          <small v-if="!lines[i]" class="bad">{{ l('invalid') }}</small>
        </div>
        <button
          @click="
            curves.push({
              expr: 'x',
              color: colors[curves.length % colors.length],
              visible: true,
            })
          "
        >
          + {{ l('curve') }}
        </button>
        <AppSelect
          v-model="degrees"
          :aria-label="l('angle')"
          :options="[
            { value: false, label: l('radians') },
            { value: true, label: l('degrees') },
          ]"
        />
        <small>+ − * / ^ · sin cos tan sqrt abs ln log exp · pi e</small>
      </div>
      <div class="stack">
        <div class="line">
          <button @click="zoom(0.8)">−</button>
          <button @click="resetView">
            {{ l('reset') }}
          </button>
          <button @click="zoom(1.25)">+</button>
          <small>{{ coords }}</small>
        </div>
        <canvas
          ref="canvas"
          class="w-full cursor-grab touch-none rounded-xl border"
          style="height: clamp(320px, 62vh, 800px)"
          @pointerdown="canvas?.setPointerCapture($event.pointerId)"
          @pointermove="move"
          @wheel.prevent="zoom($event.deltaY < 0 ? 1.12 : 1 / 1.12)"
        />
      </div>
    </div>
  </ToolPage>
</template>
