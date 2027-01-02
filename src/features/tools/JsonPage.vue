<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { useJob } from './worker'
import { useKit } from './kit'
import ToolPage from './ToolPage.vue'
import { prettyJson, jsonData } from './jsonModel'
import JsonTree from './JsonTree.vue'
import { takeText, useSendText } from './toolText'

const { l, copy } = useKit()
const value = ref(takeText('json')?.text ?? '')
const send = useSendText()
const { result, error, pending, start, clear } = useJob<ReturnType<typeof jsonData>>()
const tree = computed<ReturnType<typeof jsonData>>(
  () => result.value ?? { error: error.value },
)

watch(
  value,
  (source, _, cleanup) => {
    clear()

    if (source.length < 64000) {
      result.value = jsonData(source)

      return
    }

    if (source.length > 10 * 1024 * 1024) {
      error.value = 'tooLarge'

      return
    }

    const timer = setTimeout(() => start({ task: 'json', source }, 5000), 180)

    cleanup(() => clearTimeout(timer))
  },
  { immediate: true },
)
</script>

<template>
  <ToolPage>
    <div class="line">
      <button class="primary" :disabled="!tree.root" @click="value = prettyJson(value)">
        {{ l('format') }}
      </button>
      <button :disabled="!tree.root" @click="value = prettyJson(value, true)">
        {{ l('compact') }}
      </button>
      <button :disabled="!value" @click="copy(value)">{{ l('copy') }}</button>
      <button :disabled="!value" @click="send('diff', value)">{{ l('diff') }}</button>
      <button @click="value = ''">{{ l('clear') }}</button>
    </div>
    <textarea
      class="code"
      rows="10"
      v-model="value"
      spellcheck="false"
      placeholder='{"iNote": true}'
    />
    <p v-if="value && tree.error" class="bad">
      {{ l(tree.error) }}
      <template v-if="tree.line">
        · {{ l('line') }} {{ tree.line }}, {{ l('column') }} {{ tree.column }} ·
        {{ l('position') }} {{ tree.pos }}
      </template>
    </p>
    <p v-if="pending">…</p>
    <template v-if="tree.root">
      <h2>{{ l('tree') }}</h2>
      <JsonTree :source="value" :root="tree.root" />
    </template>
  </ToolPage>
</template>
