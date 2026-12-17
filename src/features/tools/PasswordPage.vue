<script setup lang="ts">
import { ref, watch } from 'vue'
import { alphabet, password } from './universal'
import { useKit } from './kit'
import ToolPage from './ToolPage.vue'
import ToolRange from './ToolRange.vue'

const { l, copy } = useKit()
const chars = ref(Object.values(alphabet))
const size = ref(20)
const count = ref(1)
const excluded = ref('')
const similar = ref(false)
const show = ref(false)
const result = ref('')
const invalid = ref(false)

function generate() {
  try {
    if (!Number.isInteger(count.value) || count.value < 1 || count.value > 100) {
      throw Error()
    }

    result.value = Array.from({ length: count.value }, () =>
      password(
        size.value,
        chars.value,
        excluded.value + (similar.value ? '0Oo1lI|' : ''),
      ),
    ).join('\n')
    invalid.value = false
  } catch {
    result.value = ''
    invalid.value = true
  }
}

watch([size, count, chars, excluded, similar], generate, { immediate: true, deep: true })
</script>

<template>
  <ToolPage>
    <div class="panel">
      <div class="line form-line">
        <label>
          {{ l('length') }}
          <input type="number" v-model="size" min="4" max="256" />
        </label>
        <ToolRange
          class="grow"
          :min="4"
          :max="256"
          v-model="size"
          :aria-label="l('length')"
        />
        <label>
          {{ l('amount') }}
          <input type="number" min="1" max="100" v-model="count" />
        </label>
      </div>
      <div class="line">
        <label v-for="(set, key) in alphabet" :key="key">
          <input type="checkbox" v-model="chars" :value="set" />
          {{ l(key) }}
        </label>
      </div>
      <label>
        <input type="checkbox" v-model="similar" />
        {{ l('similar') }}
      </label>
      <label>
        {{ l('exclude') }}
        <input v-model="excluded" spellcheck="false" />
      </label>
    </div>
    <div class="panel">
      <p v-if="invalid" class="bad">{{ l('invalid') }}</p>
      <pre v-else class="output code">{{
        show ? result : result.replace(/[^\n]/g, '•')
      }}</pre>
      <div class="line">
        <button class="primary" @click="generate">{{ l('generate') }}</button>
        <button @click="show = !show">{{ l(show ? 'hide' : 'show') }}</button>
        <button :disabled="!result" @click="copy(result)">{{ l('copy') }}</button>
      </div>
    </div>
  </ToolPage>
</template>
