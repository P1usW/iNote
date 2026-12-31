<script setup lang="ts">
import { computed } from 'vue'
import PlotCanvas from '../../tools/PlotCanvas.vue'
import type { Curve } from './model'

const props = defineProps<{ curve: Curve; color: string }>()
const range = computed(() => {
  const { from, to, values } = props.curve
  const ys = values.filter(Number.isFinite)

  return { from, to, min: Math.min(...ys), max: Math.max(...ys) }
})

function sample(x: number) {
  const { from, to, values } = props.curve
  const at = ((x - from) / (to - from)) * (values.length - 1)
  const i = Math.floor(at)
  const f = at - i

  if (x < from || x > to) {
    return NaN
  }

  if (!f) {
    return values[i]
  }

  return values[i] * (1 - f) + values[i + 1] * f
}
</script>

<template>
  <PlotCanvas :range="range" :lines="[sample]" :curves="[{ color, visible: true }]" />
</template>
