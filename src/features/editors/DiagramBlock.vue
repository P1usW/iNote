<script setup lang="ts">
import { Handle, Position } from '@xyflow/vue'
import { GripHorizontal } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import { blockIcons } from './diagramIcons'
import { textFonts, textSizes, type Kind, type TextStyle } from './diagramModel'

defineProps<{
  kind: Kind
  src?: string
  width?: number
  label: string
  selected: boolean
  editing: boolean
  textStyle?: TextStyle
}>()
const emit = defineEmits<{ rename: [label: string]; edit: []; finish: [] }>()
const { t } = useI18n()
const vFocus = { mounted: (el: HTMLElement) => el.focus({ preventScroll: true }) }

function rename(event: Event) {
  emit('rename', (event.target as HTMLInputElement | HTMLTextAreaElement).value)
}
</script>

<template>
  <div v-if="kind === 'group'" class="diagram-frame" :class="{ selected }">
    <div class="diagram-frame-title">
      <GripHorizontal />
      <input
        :value="label"
        :aria-label="t('groupTitle')"
        class="nodrag"
        @input="rename"
        @keydown.stop
      />
    </div>
  </div>
  <div
    v-else-if="kind === 'text'"
    class="diagram-text"
    :class="{ selected }"
    :style="
      textStyle && {
        fontFamily: textFonts[textStyle.font],
        fontSize: textSizes[textStyle.size] + 'px',
        textAlign: textStyle.align,
        color: textStyle.color,
      }
    "
    @dblclick.stop="emit('edit')"
    @keydown.enter.self.prevent.stop="emit('edit')"
    :tabindex="editing ? -1 : 0"
    :aria-label="t('text')"
  >
    <textarea
      v-if="editing"
      v-focus
      class="nodrag nowheel nopan"
      rows="1"
      :value="label"
      :aria-label="t('text')"
      :placeholder="t('textPlaceholder')"
      @input="rename"
      @keydown.stop
      @keydown.esc.prevent="emit('finish')"
      @blur="emit('finish')"
    />
    <span v-else :class="{ 'text-placeholder': !label }">
      {{ label || t('textPlaceholder') }}
    </span>
  </div>
  <div
    v-else-if="kind === 'imageNode'"
    class="diagram-block"
    :class="{ selected }"
    :style="{ width: width + 'px', padding: 0 }"
  >
    <Handle type="target" :position="Position.Left" />
    <img :src="src" :alt="label" draggable="false" style="width: 100%" />
    <Handle type="source" :position="Position.Right" />
  </div>
  <div v-else class="diagram-block" :class="['diagram-' + kind, { selected }]">
    <Handle type="target" :position="Position.Left" />
    <span class="block-kind">
      <component :is="blockIcons[kind]" />
      {{ t(kind) }}
    </span>
    <input
      :value="label"
      class="nodrag"
      :aria-label="t('blockName')"
      @input="rename"
      @keydown.stop
    />
    <Handle type="source" :position="Position.Right" />
  </div>
</template>
