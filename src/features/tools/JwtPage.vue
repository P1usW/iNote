<script setup lang="ts">
import { computed, ref } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { jwt } from './devModel'
import ToolPage from './ToolPage.vue'
import { useKit } from './kit'

const { l, locale, copy } = useKit()
const input = ref('')
const now = ref(new Date())

useIntervalFn(() => {
  now.value = new Date()
}, 1000)
const result = computed(() => {
  try {
    return jwt(input.value)
  } catch {
    return null
  }
})
const status = computed(() => {
  const p = result.value?.payload
  const time = now.value.getTime() / 1000

  return p?.exp <= time
    ? 'expired'
    : p?.nbf > time
      ? 'future'
      : typeof p?.exp === 'number'
        ? 'current'
        : ''
})
</script>

<template>
  <ToolPage>
    <p class="hint">{{ l('unverified') }}</p>
    <textarea v-model="input" class="code" spellcheck="false" placeholder="eyJ…" />
    <p v-if="input && !result" class="bad">{{ l('invalid') }}</p>
    <template v-if="result">
      <div class="panel">
        <b v-if="status" :class="{ bad: status !== 'current' }">{{ l(status) }}</b>
        <template
          v-for="(label, key) in { iat: 'issued', nbf: 'after', exp: 'expires' }"
          :key="key"
        >
          <p v-if="typeof result.payload[key] === 'number'">
            {{ l(label) }} ·
            {{ new Date(result.payload[key] * 1000).toLocaleString(locale) }}
          </p>
        </template>
      </div>
      <div class="columns">
        <div class="stack" v-for="(v, key) in result" :key="key">
          <div class="line">
            <h2>{{ key }}</h2>
            <button @click="copy(JSON.stringify(v, null, 2))">{{ l('copy') }}</button>
          </div>
          <pre class="output code">{{ JSON.stringify(v, null, 2) }}</pre>
        </div>
      </div>
    </template>
  </ToolPage>
</template>
