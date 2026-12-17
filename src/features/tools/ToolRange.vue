<script setup lang="ts">
import { computed } from 'vue'

const value = defineModel<number | string>({ required: true })
const props = withDefaults(defineProps<{ min: number; max: number; step?: number }>(), {
  step: 1,
})
const fill = computed(() => {
  const ratio = (Number(value.value) - props.min) / (props.max - props.min)

  return Math.min(1, Math.max(0, ratio)) * 100 + '%'
})
</script>

<template>
  <input
    type="range"
    :value="Number(value)"
    :min="min"
    :max="max"
    :step="step"
    :style="{ '--fill': fill }"
    @input="value = ($event.target as HTMLInputElement).valueAsNumber"
  />
</template>

<style scoped>
input {
  min-width: 0;
  width: 100%;
  cursor: pointer;
  border-radius: var(--radius-sm);
}
@media not (forced-colors: active) {
  input {
    appearance: none;
    background: transparent;
  }
  input::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 999px;
    background: linear-gradient(
      to right,
      var(--primary) var(--fill),
      color-mix(in srgb, var(--foreground) 15%, transparent) var(--fill)
    );
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 16px;
    height: 16px;
    margin-top: -5px;
    border-radius: 50%;
    border: 2px solid var(--primary);
    background: var(--background);
    box-shadow: 0 1px 3px #0002;
  }
  input:is(:hover, :focus-visible)::-webkit-slider-thumb {
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--ring) 24%, transparent);
  }
}
</style>
