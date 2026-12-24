<script setup lang="ts" generic="T extends string | number | boolean | string[]">
import { computed, ref, type CSSProperties } from 'vue'
import { playUiSound } from '@/ui/sounds'
import { Select, SelectContent, SelectItem, SelectTrigger } from '.'

defineOptions({ inheritAttrs: false })
type Value = string | number | boolean
type Option =
  Value | { value: Value; label: string; disabled?: boolean; style?: CSSProperties }
const props = defineProps<{
  modelValue?: T
  options: readonly Option[]
  disabled?: boolean
  required?: boolean
  multiple?: boolean
  placeholder?: string
  allLabel?: string
  cell?: boolean
  range?: boolean
}>()
const emit = defineEmits<{ 'update:modelValue': [value: T]; change: [value: T] }>()
const open = ref(false)
// Avoid building a hidden options list for every cell of a large spreadsheet.
const prepared = ref(!props.cell)
const label = ref<HTMLElement>()
const items = computed(() =>
  props.options.map((option) => {
    const item =
      typeof option === 'object' ? option : { value: option, label: String(option) }

    // Nonempty keys distinguish blank choices, numbers and booleans in Reka.
    return { ...item, key: JSON.stringify(item.value) }
  }),
)
const selected = computed(() =>
  Array.isArray(props.modelValue)
    ? props.modelValue.map((v) => JSON.stringify(v))
    : JSON.stringify(props.modelValue),
)
const title = computed(() => {
  const choices = items.value.filter((item) =>
    Array.isArray(selected.value)
      ? selected.value.includes(item.key)
      : selected.value === item.key,
  )

  if (props.allLabel && choices.length && choices.length === items.value.length) {
    return props.allLabel
  }

  return choices.map((item) => item.label).join(', ')
})

function sound(effect: 'menu' | 'select') {
  if (label.value?.closest('[data-ui-sounds]') && !label.value.closest('[data-quiet]')) {
    playUiSound(effect)
  }
}

function choose(keys: unknown) {
  const values = items.value.filter((item) =>
    Array.isArray(keys) ? keys.includes(item.key) : keys === item.key,
  )

  if (!props.multiple && !values.length) {
    return
  }

  const value = (props.multiple ? values.map((item) => item.value) : values[0].value) as T

  if (JSON.stringify(value) === JSON.stringify(props.modelValue)) {
    return
  }

  emit('update:modelValue', value)
  emit('change', value)
  sound('select')
}

function setOpen(value: boolean) {
  if (value && !open.value) {
    prepared.value = true
    sound('menu')
  }

  open.value = value
}

// Keep mousedown and mouseenter available for spreadsheet range selection.
function press(e: PointerEvent) {
  if (props.cell && e.pointerType !== 'touch') {
    e.stopImmediatePropagation()
  }
}

function click(e: MouseEvent) {
  if (props.cell && !props.range && !e.shiftKey && !open.value) {
    setOpen(true)
  }
}
</script>

<template>
  <Select
    :model-value="selected"
    :open="open"
    :multiple="multiple"
    :required="required"
    :disabled="disabled"
    @update:open="setOpen"
    @update:model-value="choose"
  >
    <SelectTrigger
      v-bind="$attrs"
      @focus="prepared = true"
      @pointerdown="press"
      @click="click"
    >
      <span ref="label" class="truncate min-w-0">{{ title || placeholder || '—' }}</span>
    </SelectTrigger>
    <SelectContent
      v-if="prepared"
      position="popper"
      align="start"
      :aria-multiselectable="multiple || undefined"
      :collision-padding="8"
      class="p-1"
    >
      <SelectItem
        v-for="item in items"
        :key="item.key"
        :value="item.key"
        :checkbox="multiple && !cell"
        :disabled="item.disabled"
        :style="item.style"
      >
        {{ item.label }}
      </SelectItem>
    </SelectContent>
  </Select>
</template>
