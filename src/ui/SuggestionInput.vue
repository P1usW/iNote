<script setup lang="ts">
import {
  ComboboxRoot,
  ComboboxAnchor,
  ComboboxInput,
  ComboboxContent,
  ComboboxPortal,
  ComboboxItem,
  ComboboxViewport,
} from 'reka-ui'
import { ref } from 'vue'
import { playUiSound } from './sounds'

defineOptions({ inheritAttrs: false })
defineProps<{ options: readonly string[] }>()
const text = defineModel<string>({ required: true })
const host = ref<HTMLElement>()

function choose(value: unknown) {
  if (typeof value === 'string') {
    text.value = value

    if (host.value?.closest('[data-ui-sounds]') && !host.value.closest('[data-quiet]')) {
      playUiSound('select')
    }
  }
}
</script>

<template>
  <ComboboxRoot
    as-child
    :model-value="text"
    :reset-search-term-on-blur="false"
    :reset-search-term-on-select="false"
    open-on-click
    @update:model-value="choose"
  >
    <div ref="host" class="min-w-0">
      <ComboboxAnchor as-child>
        <ComboboxInput v-model="text" v-bind="$attrs" class="w-full" />
      </ComboboxAnchor>
      <ComboboxPortal>
        <ComboboxContent
          position="popper"
          :side-offset="4"
          :collision-padding="8"
          class="suggestions"
        >
          <ComboboxViewport>
            <ComboboxItem v-for="option in options" :key="option" :value="option">
              {{ option }}
            </ComboboxItem>
          </ComboboxViewport>
        </ComboboxContent>
      </ComboboxPortal>
    </div>
  </ComboboxRoot>
</template>

<style scoped>
.suggestions {
  z-index: 65;
  background: var(--popover);
  color: var(--popover-foreground);
  box-shadow: 0 6px 20px #0002;
  min-width: var(--reka-combobox-trigger-width);
  max-height: min(240px, var(--reka-combobox-content-available-height));
  overflow: auto;
  padding: 4px;
  border: 1px solid var(--border);
  border-radius: 8px;
}
.suggestions:not(:has([role='option']:not([hidden]))) {
  visibility: hidden;
}
.suggestions [role='option'] {
  cursor: pointer;
  padding: 5px 8px;
  border-radius: 6px;
}
.suggestions [data-highlighted] {
  background: var(--accent);
}
</style>
