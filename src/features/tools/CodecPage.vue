<script setup lang="ts">
import { computed, ref } from 'vue'
import { codec } from './devModel'
import ToolPage from './ToolPage.vue'
import { useKit } from './kit'

const { l, copy } = useKit()
const input = ref('')
const type = ref('Base64')
const decode = ref(false)
const output = computed(() => {
  try {
    return codec(input.value, type.value, decode.value)
  } catch {
    return null
  }
})

function swap() {
  input.value = output.value || ''
  decode.value = !decode.value
}
</script>

<template>
  <ToolPage>
    <div class="line">
      <button
        v-for="v in ['Base64', 'Base64URL', 'URL', 'HTML', 'Unicode', 'HEX']"
        :key="v"
        :aria-pressed="type === v"
        @click="type = v"
      >
        {{ v }}
      </button>
    </div>
    <div class="line">
      <button
        v-for="v in [false, true]"
        :key="String(v)"
        :aria-pressed="decode === v"
        @click="decode = v"
      >
        {{ l(v ? 'decode' : 'encode') }}
      </button>
      <button :disabled="!output" @click="swap">⇄ {{ l('swap') }}</button>
    </div>
    <div class="columns">
      <label>
        {{ l('source') }}
        <textarea class="code" rows="14" v-model="input" spellcheck="false" />
      </label>
      <label>
        {{ l('result') }}
        <textarea
          readonly
          class="code"
          rows="14"
          :class="{ bad: output === null }"
          :value="output ?? l('invalid')"
        />
      </label>
    </div>
    <div class="line">
      <button @click="input = ''">{{ l('clear') }}</button>
      <button class="primary" :disabled="!output" @click="copy(output || '')">
        {{ l('copy') }}
      </button>
    </div>
  </ToolPage>
</template>
