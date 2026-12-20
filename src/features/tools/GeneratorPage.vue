<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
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
        <AppSelect
          :aria-label="l('type')"
          v-model="field.type"
          :options="
            types.map((value) => ({ value, label: value === 'UUID' ? value : l(value) }))
          "
        />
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
        <AppSelect
          :aria-label="l('language')"
          v-model="language"
          :options="[
            { value: 'ru', label: 'Русский' },
            { value: 'en', label: 'English' },
          ]"
        />
        <AppSelect v-model="format" aria-label="JSON / CSV" :options="['JSON', 'CSV']" />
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
