<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { TextAlignStart, TextAlignCenter, TextAlignEnd, Palette } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { textAlignments, textFonts, textSizes, type TextStyle } from './diagramModel'

const props = defineProps<{ textStyle: TextStyle }>()
const emit = defineEmits<{ change: [style: TextStyle] }>()
const { t } = useI18n()
const alignIcons = { left: TextAlignStart, center: TextAlignCenter, right: TextAlignEnd }
const colors = {
  white: '#ffffff',
  black: '#000000',
  red: '#ff0000',
  blue: '#0000ff',
  green: '#008000',
}
const rgb = ref<number[]>()
const colorPreview = computed(() => {
  if (
    !rgb.value?.every((value) => Number.isInteger(value) && value >= 0 && value <= 255)
  ) {
    return undefined
  }

  return '#' + rgb.value.map((value) => value.toString(16).padStart(2, '0')).join('')
})

watch(
  () => props.textStyle,
  () => {
    rgb.value = undefined
  },
)

function update<K extends keyof TextStyle>(key: K, value: TextStyle[K]) {
  if (value !== props.textStyle[key]) {
    emit('change', { ...props.textStyle, [key]: value })
  }
}

function channels(color: string) {
  return [1, 3, 5].map((start) => parseInt(color.slice(start, start + 2), 16))
}

function togglePalette() {
  rgb.value = rgb.value ? undefined : channels(props.textStyle.color ?? '#000000')
}

function applyColor() {
  if (!colorPreview.value) {
    return
  }

  update('color', colorPreview.value)
  rgb.value = undefined
}
</script>

<template>
  <div
    class="diagram-text-tools"
    role="group"
    :aria-label="t('textStyle')"
    @keydown.esc.stop="rgb = undefined"
  >
    <AppSelect
      :aria-label="t('font')"
      :model-value="textStyle.font"
      @change="update('font', $event as TextStyle['font'])"
      :options="
        Object.entries(textFonts).map(([value, fontFamily]) => ({
          value,
          label: value,
          style: { fontFamily },
        }))
      "
    />
    <div role="group" :aria-label="t('fontSize')">
      <Button
        v-for="(pixels, size) in textSizes"
        :key="size"
        variant="ghost"
        size="icon-xs"
        :title="pixels + ' px'"
        :aria-pressed="textStyle.size === size"
        @mousedown.prevent
        @click="update('size', size)"
      >
        {{ size }}
      </Button>
    </div>
    <div role="group" :aria-label="t('alignment')">
      <Button
        v-for="align in textAlignments"
        :key="align"
        variant="ghost"
        size="icon-sm"
        :title="t('align.' + align)"
        :aria-label="t('align.' + align)"
        :aria-pressed="textStyle.align === align"
        @mousedown.prevent
        @click="update('align', align)"
      >
        <component :is="alignIcons[align]" />
      </Button>
    </div>
    <div role="group" :aria-label="t('textColor')">
      <Button
        v-for="(color, name) in colors"
        :key="name"
        variant="ghost"
        size="icon-xs"
        :title="t('colors.' + name)"
        :aria-label="t('colors.' + name)"
        :aria-pressed="textStyle.color?.toLowerCase() === color"
        @mousedown.prevent
        @click="update('color', color)"
      >
        <span class="text-swatch" :style="{ backgroundColor: color }"></span>
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        :title="t('customColor')"
        :aria-label="t('customColor')"
        :aria-expanded="!!rgb"
        @click="togglePalette"
      >
        <Palette />
      </Button>
    </div>
    <Transition name="float">
      <form v-if="rgb" @submit.prevent="applyColor">
        <input
          type="color"
          :aria-label="t('textColor')"
          :value="colorPreview ?? '#000000'"
          @input="rgb = channels(($event.target as HTMLInputElement).value)"
        />
        <label v-for="(channel, index) in ['R', 'G', 'B']" :key="channel">
          {{ channel }}
          <input v-model.number="rgb[index]" type="number" min="0" max="255" required />
        </label>
        <Button type="submit" size="sm" :disabled="!colorPreview">
          {{ t('applyColor') }}
        </Button>
      </form>
    </Transition>
  </div>
</template>
