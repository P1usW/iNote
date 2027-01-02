<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import Papa from 'papaparse'
import { useI18n } from 'vue-i18n'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { batchRecords } from '@/api'
import { active } from '../profiles/session'
import { run, report } from '@/ui/feedback'
import { bankDate, bankAmount, paymentKey } from './financeModel'
import type { Transaction } from './lifeModel'

const props = defineProps<{
  rows: Transaction[]
  accounts: { label: string; value: string }[]
  categories: { id: string; name: string }[]
  currency: string
}>()
const emit = defineEmits<{ saved: [] }>()
const { t } = useI18n()
const profile = active.value!
const raw = ref('')
const account = ref(props.accounts[0]?.value ?? 'main')
const separator = ref(';')
const headers = ref(true)
const format = ref('DD-MM-YYYY')
const decimal = ref(',')
const mapping = ref({ date: 0, amount: 1, notes: 2, category: -1, currency: -1 })
const labels = {
  date: 'kit.date',
  amount: 'finAmount',
  notes: 'kit.notes',
  category: 'kit.category',
  currency: 'finCurrency',
}
const parsed = computed(() =>
  Papa.parse<string[]>(raw.value, {
    skipEmptyLines: 'greedy',
    delimiter: separator.value,
  }),
)
const options = computed(() => [
  { label: '—', value: -1 },
  ...(parsed.value.data[0] ?? []).map((name, i) => ({
    label: i + 1 + ' · ' + name.slice(0, 40),
    value: i,
  })),
])
const ignored = ref(new Set<number>())
const fallback = ref('other')

async function load(e: Event) {
  const file = (e.target as HTMLInputElement).files?.[0]

  if (!file) {
    return
  }

  raw.value = await file.text()
  separator.value = Papa.parse(raw.value, { preview: 5 }).meta.delimiter || ';'
}

const preview = computed(() => {
  const seen = new Set(props.rows.filter((r) => !r.to).map(paymentKey))
  const cfg = mapping.value

  return parsed.value.data.slice(headers.value ? 1 : 0).map((values, index) => {
    const read = (key: keyof typeof cfg) => values[cfg[key]]?.trim() ?? ''
    const category =
      props.categories.find((c) =>
        [c.name.toLowerCase(), c.id].includes(read('category').toLowerCase()),
      )?.id ?? fallback.value
    const row = {
      id: crypto.randomUUID(),
      date: bankDate(read('date'), format.value),
      account: account.value,
      category,
      notes: read('notes'),
      cents: bankAmount(read('amount'), decimal.value) ?? 0,
    }
    const key = paymentKey(row)
    const duplicate = seen.has(key)

    seen.add(key)
    const invalid =
      !row.date ||
      !row.cents ||
      cfg.date === cfg.amount ||
      values.length !== parsed.value.data[0].length ||
      (cfg.currency >= 0 && read('currency').toUpperCase() !== props.currency)

    return { row, index, invalid, duplicate, values }
  })
})

watch(
  preview,
  (items) => {
    ignored.value = new Set(
      items.filter((r) => r.invalid || r.duplicate).map((r) => r.index),
    )
  },
  { immediate: true },
)
const chosen = computed(() =>
  preview.value.filter((r) => !r.invalid && !ignored.value.has(r.index)),
)

function save() {
  return run(async () => {
    await batchRecords(
      profile,
      chosen.value.map(({ row }) => ({
        kind: 'finance_transactions',
        id: row.id,
        previous: null,
        row,
      })),
    )
    raw.value = ''
    emit('saved')
  })
}
</script>

<template>
  <section class="panel">
    <h2>{{ t('finImport') }} · {{ currency }}</h2>
    <input type="file" accept=".csv,text/csv" @change="load($event).catch(report)" />
    <div class="line">
      <AppSelect v-model="account" :options="accounts" />
      <AppSelect
        v-model="separator"
        :options="
          [';', ',', '|', { label: 'Tab', value: '\t' }].map((o) =>
            typeof o === 'string' ? { value: o, label: o } : o,
          )
        "
      />
      <label>
        <input type="checkbox" v-model="headers" />
        {{ t('finHeaders') }}
      </label>
    </div>
    <template v-if="raw">
      <h3>{{ t('finColumns') }}</h3>
      <div class="fields">
        <label v-for="(label, key) in labels" :key="key">
          {{ t(label) }}
          <AppSelect v-model="mapping[key]" :options="options" />
        </label>
        <label>
          {{ t('kit.date') }}
          <AppSelect
            v-model="format"
            :options="['DD-MM-YYYY', 'YYYY-MM-DD', 'MM-DD-YYYY']"
          />
        </label>
        <label>
          {{ t('finFormat') }}
          <AppSelect
            v-model="decimal"
            :options="[
              { value: ',', label: '1 234,56' },
              { value: '.', label: '1,234.56' },
            ]"
          />
        </label>
        <label>
          {{ t('kit.category') }}
          <AppSelect
            v-model="fallback"
            :options="categories.map((c) => ({ value: c.id, label: c.name }))"
          />
        </label>
      </div>
      <p class="text-destructive" v-for="error in parsed.errors" :key="error.code">
        {{ error.message }}
      </p>
      <div class="max-h-96 overflow-auto">
        <label v-for="r in preview" :key="r.index" class="line row">
          <input
            type="checkbox"
            :disabled="r.invalid"
            :checked="!ignored.has(r.index)"
            @change="
              ignored.has(r.index) ? ignored.delete(r.index) : ignored.add(r.index)
            "
          />
          <span class="grow">
            {{
              r.invalid
                ? r.values.join(' · ')
                : [
                    r.row.date,
                    r.row.cents / 100,
                    r.row.notes,
                    categories.find((c) => c.id === r.row.category)?.name,
                  ].join(' · ')
            }}
          </span>
          <b v-if="r.invalid || r.duplicate" class="text-destructive">
            {{ t(r.invalid ? 'finInvalid' : 'finDuplicate') }}
          </b>
        </label>
      </div>
      <button
        class="primary"
        :disabled="!chosen.length || !!parsed.errors.length"
        @click="save"
      >
        {{ t('finImport') }} · {{ chosen.length }}
      </button>
    </template>
  </section>
</template>
