<script setup lang="ts">
import { ref, watch } from 'vue'
import { types, type Field } from './devModel'
import { useKit } from './kit'
import { useJob } from './worker'
import ToolPage from './ToolPage.vue'

const { l, locale, copy, download } = useKit()
const fields = ref<Field[]>(
  ['UUID', 'first', 'email'].map((type) => ({
    name: type === 'UUID' ? 'id' : type,
    type,
    options: '',
  })),
)
const count = ref(10)
const language = ref(locale.value)
const format = ref('JSON')
const { result, error, pending, start, clear } = useJob<string>()

watch([fields, count, language, format], clear, { deep: true })
</script>

<template>
  <ToolPage>
    <div class="panel">
      <div v-for="(field, i) in fields" :key="i" class="line">
        <input
          class="grow"
          v-model="field.name"
          :placeholder="l('field')"
          maxlength="100"
        />
        <select :aria-label="l('type')" v-model="field.type">
          <option v-for="key in types" :key="key" :value="key">
            {{ key === 'UUID' ? key : l(key) }}
          </option>
        </select>
        <input
          v-if="field.type === 'choice'"
          v-model="field.options"
          :placeholder="l('list')"
          maxlength="500"
        />
        <button @click="fields.splice(i, 1)">{{ l('remove') }}</button>
      </div>
      <button
        :disabled="fields.length >= 50"
        @click="fields.push({ name: '', type: 'string', options: '' })"
      >
        + {{ l('field') }}
      </button>
      <div class="line form-line">
        <label>
          {{ l('amount') }}
          <input type="number" min="1" max="10000" v-model="count" />
        </label>
        <select :aria-label="l('language')" v-model="language">
          <option value="ru">Русский</option>
          <option value="en">English</option>
        </select>
        <select v-model="format" aria-label="JSON / CSV">
          <option>JSON</option>
          <option>CSV</option>
        </select>
        <button
          class="primary"
          :disabled="pending"
          @click="start({ task: 'generate', fields, count, format, language }, 10000)"
        >
          {{ pending ? '…' : l('generate') }}
        </button>
      </div>
    </div>
    <p class="bad" v-if="error">{{ l(error) }}</p>
    <template v-if="result">
      <div class="line">
        <h2>{{ l('preview') }}</h2>
        <button @click="copy(result)">{{ l('copy') }}</button>
        <button @click="download('data.' + format.toLowerCase(), result)">
          {{ l('download') }}
        </button>
      </div>
      <pre class="output code"
        >{{ result.slice(0, 20000) }}{{ result.length > 20000 ? '…' : '' }}</pre>
    </template>
  </ToolPage>
</template>
