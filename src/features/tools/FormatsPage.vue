<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { writeDraft } from '@/api'
import { active } from '@/features/profiles/session'
import { folders, loadFolders } from '@/features/workspace/folders'
import { documentRoute } from '@/navigation'
import { run } from '@/ui/feedback'
import { useKit } from './kit'
import { useSendText } from './toolText'
import { prettyJson } from './jsonModel'
import {
  formats,
  checkJsonConversion,
  detectFormat,
  detectSeparator,
  separators,
  parseData,
  tableData,
  toCsv,
  toTable,
  serializeData,
  issue,
  type Format,
} from './formatModel'
import ToolPage from './ToolPage.vue'
import TextSource from './TextSource.vue'

const { l, copy, download } = useKit()
const { te } = useI18n()
const router = useRouter()
const send = useSendText()
const source = ref('')
const filename = ref('')
const from = ref<Format | 'auto'>('auto')
const to = ref<Format>('CSV')
const options = ref({ delimiter: ',', indent: 2, header: true })
const csvInput = ref({ delimiter: ',', header: true })
const delimiterOptions = separators.map((value) => ({
  value,
  label: value === '\t' ? 'Tab' : value,
}))
const flatten = ref(true)
const excluded = ref<string[]>([])
const folder = ref(folders.value[0]?.path ?? '')
const name = ref('Data')
const detected = computed(() => detectFormat(source.value, filename.value))
const input = computed(() => (from.value === 'auto' ? detected.value : from.value))
const csv = computed(() => input.value === 'CSV' || to.value === 'CSV')
const fields = computed(
  () => parsed.value?.table?.fields.filter((f) => !excluded.value.includes(f)) ?? [],
)
const parsed = computed(() => {
  if (!source.value.trim()) {
    return
  }

  try {
    const value = parseData(source.value, input.value, {
      ...options.value,
      ...csvInput.value,
    })

    if (input.value === 'JSON' && to.value !== 'JSON') {
      checkJsonConversion(source.value)
    }

    const table = csv.value ? tableData(value, flatten.value) : undefined
    const examples = table?.nested
      ? [true, false].map((flag) => {
          let sample

          try {
            sample = tableData(Array.isArray(value) ? value.slice(0, 1) : value, flag)
          } catch {
            return l('csvCollision')
          }

          return sample.fields.length
            ? toCsv(sample, { ...options.value, header: true }, sample.fields).slice(
                0,
                200,
              )
            : ''
        })
      : []

    return { value, table, examples }
  } catch (error) {
    return { error: issue(error, source.value) }
  }
})
const converted = computed(() => {
  const data = parsed.value

  if (!data || data.error) {
    return data
  }

  try {
    if (input.value === 'JSON' && to.value === 'JSON') {
      return { text: prettyJson(source.value, false, options.value.indent, 16000000) }
    }

    const text =
      to.value === 'CSV'
        ? toCsv(data.table!, options.value, fields.value)
        : serializeData(data.value, to.value, options.value.indent)

    return { text }
  } catch (error) {
    return { error: issue(error, source.value) }
  }
})
const output = computed(() =>
  converted.value && 'text' in converted.value ? converted.value.text : '',
)
const error = computed(() =>
  converted.value && 'error' in converted.value ? converted.value.error : undefined,
)

watch(
  [source, from, flatten, () => csvInput.value.header, () => csvInput.value.delimiter],
  () => {
    excluded.value = []
  },
)

function load(text: string, file: string) {
  source.value = text
  filename.value = file
  from.value = 'auto'

  if (detected.value === 'CSV') {
    csvInput.value.delimiter = detectSeparator(text)
  }
}

function paste(event: ClipboardEvent) {
  const text = event.clipboardData?.getData('text/plain')

  if (text && from.value === 'auto' && detectFormat(text) === 'CSV') {
    csvInput.value.delimiter = detectSeparator(text)
  }
}

async function openTable() {
  const profile = active.value!
  const data = parsed.value?.table
  const path = folder.value
  const file = name.value.trim() + '.table.json'

  if (!data || !path) {
    return
  }

  const ok = await run(async () => {
    await writeDraft(profile, path, file, JSON.stringify(toTable(data, fields.value)))
    await loadFolders()

    return true
  })

  if (ok && active.value === profile) {
    await router.push(documentRoute(path, file))
  }
}
</script>

<template>
  <ToolPage>
    <div class="line">
      <TextSource @load="load" />
      <label>
        {{ l('indentSize') }}
        <AppSelect v-model="options.indent" :options="[2, 4, 8]" />
      </label>
    </div>
    <div class="columns">
      <div class="panel">
        <div class="line">
          <h2 class="grow">{{ l('source') }}</h2>
          <AppSelect
            v-model="from"
            :aria-label="l('source')"
            :options="[
              {
                value: 'auto',
                label: l('autoDetect') + (source ? ' · ' + detected : ''),
              },
              ...formats,
            ]"
          />
        </div>
        <div v-if="input === 'CSV'" class="line">
          <label>
            {{ l('csvDelimiter') }}
            <AppSelect v-model="csvInput.delimiter" :options="delimiterOptions" />
          </label>
          <label>
            <input type="checkbox" v-model="csvInput.header" />
            {{ l('csvHeader') }}
          </label>
        </div>
        <textarea
          v-model="source"
          @paste="paste"
          @input="filename = ''"
          class="code"
          rows="12"
          spellcheck="false"
          :aria-label="l('source')"
          placeholder='[{"id": 1, "name": "iNote"}]'
        />
      </div>
      <div class="panel">
        <div class="line">
          <h2 class="grow">{{ l('result') }}</h2>
          <AppSelect v-model="to" :aria-label="l('result')" :options="formats" />
        </div>
        <div v-if="to === 'CSV'" class="line">
          <label>
            {{ l('csvDelimiter') }}
            <AppSelect v-model="options.delimiter" :options="delimiterOptions" />
          </label>
          <label>
            <input type="checkbox" v-model="options.header" />
            {{ l('csvHeader') }}
          </label>
        </div>
        <textarea
          readonly
          class="code"
          rows="12"
          :aria-label="l('result')"
          :value="output"
        />
      </div>
    </div>
    <p v-if="error" role="alert" class="bad">
      {{ l('line') }} {{ error.line }} ·
      {{ te('kit.' + error.message) ? l(error.message) : error.message }}
      <button v-if="error.message === 'csvCollision'" @click="flatten = false">
        {{ l('jsonCell') }}
      </button>
      <br />
      <code>{{ error.fragment }}</code>
    </p>
    <p v-if="source && (input !== 'JSON' || to !== 'JSON')" class="hint">
      {{ l('conversionLoss') }}
    </p>
    <div v-if="parsed?.table" class="panel">
      <h2>{{ l('preview') }}</h2>
      <div v-if="to === 'CSV' && parsed.table.nested" class="columns">
        <button
          v-for="(sample, i) in parsed.examples"
          :key="i"
          :aria-pressed="flatten === (i === 0)"
          class="stack"
          @click="flatten = i === 0"
        >
          {{ l(i === 0 ? 'flattenFields' : 'jsonCell') }}
          <code class="whitespace-pre-wrap">{{ sample }}</code>
        </button>
      </div>
      <div v-if="to === 'CSV'" class="line">
        <label v-for="field in parsed.table.fields" :key="field">
          <input
            type="checkbox"
            :checked="!excluded.includes(field)"
            @change="
              excluded = excluded.includes(field)
                ? excluded.filter((f) => f !== field)
                : [...excluded, field]
            "
          />
          {{ field }}
        </label>
      </div>
      <div class="overflow-auto">
        <table class="w-full text-left text-sm">
          <thead>
            <tr>
              <th v-for="field in fields" :key="field">{{ field }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(row, i) in parsed.table.rows.slice(0, 5)" :key="i">
              <td v-for="field in fields" :key="field">{{ row.get(field) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
    <div v-if="output" class="line">
      <button class="primary" @click="copy(output)">{{ l('copy') }}</button>
      <button @click="download('data.' + to.toLowerCase(), output)">
        {{ l('download') }}
      </button>
      <button @click="send('diff', source, output)">{{ l('diff') }}</button>
      <button v-if="to === 'JSON'" @click="send('json', output)">{{ l('json') }}</button>
    </div>
    <div v-if="to === 'CSV' && output" class="line">
      <AppSelect
        v-model="folder"
        :options="folders.map((f) => f.path)"
        :placeholder="l('tableFolder')"
        :aria-label="l('tableFolder')"
      />
      <input v-model="name" :aria-label="l('name')" />
      <button :disabled="!folder || !name.trim()" @click="openTable">
        {{ l('openTable') }}
      </button>
      <small v-if="!folders.length">{{ l('tableFolder') }}</small>
    </div>
  </ToolPage>
</template>

<style scoped>
td,
th {
  padding: 7px 10px;
  border-bottom: 1px solid var(--border);
  max-width: 320px;
  overflow-wrap: anywhere;
}
</style>
