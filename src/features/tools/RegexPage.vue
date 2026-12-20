<script setup lang="ts">
import { toggleDetails } from '@/ui/motion'
import { ref, watch, computed } from 'vue'
import { useKit } from './kit'
import { useJob } from './worker'
import type { matchText } from './devModel'
import ToolPage from './ToolPage.vue'

const { l, copy } = useKit()
const pattern = ref('(\\d+)')
const flags = ref(['g'])
const text = ref('iNote 2026')
const sub = ref('[$1]')
const { result, error, pending, start, clear } = useJob<ReturnType<typeof matchText>>()

watch(
  [pattern, flags, text, sub],
  (_, __, cleanup) => {
    clear()

    if (!pattern.value) {
      return
    }

    if (text.value.length > 200000 || sub.value.length > 1000) {
      error.value = 'tooLarge'

      return
    }

    const id = setTimeout(
      () =>
        start({
          task: 'regex',
          pattern: pattern.value,
          flags: flags.value.join(''),
          text: text.value,
          sub: sub.value,
        }),
      220,
    )

    cleanup(() => clearTimeout(id))
  },
  { immediate: true },
)
const parts = computed(
  () =>
    result.value?.found.map((m, i, arr) => ({
      ...m,
      before: text.value.slice(arr[i - 1]?.end || 0, m.start),
    })) || [],
)
</script>

<template>
  <ToolPage>
    <div class="panel">
      <label>
        {{ l('expression') }}
        <input v-model="pattern" class="code" spellcheck="false" />
      </label>
      <div class="line">
        <b>{{ l('flags') }}</b>
        <label v-for="f in 'gimsuy'" :key="f">
          <input v-model="flags" type="checkbox" :value="f" />
          {{ f }}
        </label>
      </div>
      <details @click="toggleDetails">
        <summary>JavaScript RegExp</summary>
        <pre class="code">
\d → 0–9     \s → ␣     \w → a–z A–Z 0–9 _
^ → ⇤    $ → ⇥    + → 1…    * → 0…    ? → 0,1
(abc) → $1     [abc] → a | b | c</pre>
      </details>
    </div>
    <div class="columns">
      <label>
        {{ l('source') }}
        <textarea v-model="text" class="code" rows="8" />
      </label>
      <div class="tool-field self-stretch">
        <span>{{ l('matches') }} · {{ result?.found.length || 0 }}</span>
        <p v-if="error" class="bad">{{ l(error) }}</p>
        <div v-else class="output code flex-auto">
          <template v-for="(p, i) in parts" :key="i">
            {{ p.before }}
            <mark>{{ text.slice(p.start, p.end) || '∅' }}</mark>
          </template>
          {{ pending ? '…' : text.slice(parts.at(-1)?.end || 0) }}
        </div>
      </div>
    </div>
    <details @click="toggleDetails" v-if="result?.found.length">
      <summary>{{ l('groups') }}</summary>
      <div class="output code">
        <div v-for="(p, i) in parts" :key="i">
          {{ p.start }}–{{ p.end }} · {{ p.groups.join(' | ') }}
        </div>
      </div>
    </details>
    <label>
      {{ l('replace') }}
      <input v-model="sub" class="code" />
    </label>
    <template v-if="result">
      <div class="line">
        <h2>{{ l('result') }}</h2>
        <button @click="copy(result.result)">{{ l('copy') }}</button>
      </div>
      <pre class="output code">{{ result.result }}</pre>
    </template>
  </ToolPage>
</template>
