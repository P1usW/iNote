<script setup lang="ts">
import { toggleDetails } from '@/ui/motion'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref, watch } from 'vue'
import { parseDate } from '@internationalized/date'
import { run } from '@/ui/feedback'
import { useKit } from './kit'
import { useRecords } from './records'
import { csv } from './devModel'
import { totals, cents, localDate, type Transaction } from './lifeModel'
import ToolPage from './ToolPage.vue'
import CategoryIconPicker from './CategoryIconPicker.vue'

interface Category {
  id: string
  name: string
  icon: string
  color: string
}
interface Settings {
  id: string
  opening: number
  currency: string
}
const { l, locale, download, confirmRemove } = useKit()
const settings = useRecords<Settings>('finance_settings')
const custom = useRecords<Category>('finance_categories')
const { rows, save, remove, ready } = useRecords<Transaction>('finance_transactions')
const month = ref(localDate().slice(0, 7))
const search = ref('')
const filter = ref('')
const defaults = ['food', 'transport', 'home', 'health', 'salary', 'other']
const colors = ['#419969', '#d89930', '#567bbd', '#d96777', '#9676ca', '#799299']
const icons = ['🍽', '🚗', '🏠', '💊', '💼', '📦']
const categories = computed(() => [
  ...defaults.map((id, i) => ({ id, name: l(id), icon: icons[i], color: colors[i] })),
  ...custom.rows.value,
])
const category = (id: string) =>
  categories.value.find((c) => c.id === id) || categories.value[5]
const prefs = computed(
  () => settings.rows.value[0] || { id: 'settings', currency: 'RUB', opening: 0 },
)
const currency = ref('RUB')
const opening = ref('0')

watch(prefs, (p) => {
  currency.value = p.currency
  opening.value = String(p.opening / 100)
})
const money = (n: number) =>
  new Intl.NumberFormat(locale.value, {
    style: 'currency',
    currency: prefs.value.currency,
  }).format(n / 100)
const stats = computed(() => totals(rows.value, month.value, prefs.value.opening))
const history = computed(() => {
  const date = parseDate((month.value || localDate().slice(0, 7)) + '-01')
  const data = Array.from({ length: 6 }, (_, i) => {
    const period = date
      .subtract({ months: 5 - i })
      .toString()
      .slice(0, 7)

    return { period, ...totals(rows.value, period, 0) }
  })
  const max = Math.max(1, ...data.flatMap((r) => [r.expense, r.income]))

  return data.map((r) => ({ ...r, max }))
})
const pie = computed(() => {
  let sum = 0

  return (
    'conic-gradient(' +
    Array.from(stats.value.groups, ([key, v]) => {
      const prev = sum

      sum += (v / stats.value.expense) * 100

      return category(key).color + ' ' + prev + '% ' + sum + '%'
    }).join(',') +
    ')'
  )
})
const filtered = computed(() =>
  rows.value
    .filter(
      (r) =>
        r.date.startsWith(month.value) &&
        (!filter.value || r.category === filter.value) &&
        [r.notes, category(r.category).name, r.cents / 100]
          .join(' ')
          .toLowerCase()
          .includes(search.value.toLowerCase()),
    )
    .sort((a, b) => b.date.localeCompare(a.date)),
)
const blank = () => ({
  id: '',
  category: 'food',
  notes: '',
  date: localDate(),
  amount: '',
  income: false,
})
const draft = ref(blank())
const amount = computed(() => cents(draft.value.amount))
const cat = ref({ name: '', icon: '🔹', color: '#318b80' })

function configure() {
  const value = cents(opening.value)

  if (value === null) {
    return
  }

  return run(() =>
    settings.save({
      id: 'settings',
      opening: value,
      currency: rows.value.length ? prefs.value.currency : currency.value,
    }),
  )
}

function addCategory() {
  return run(async () => {
    await custom.save({ ...cat.value, id: crypto.randomUUID() })
    cat.value.name = ''
  })
}

function deleteCategory(c: Category) {
  confirmRemove(async () => {
    await custom.remove(c.id)
    filter.value = ''

    if (draft.value.category === c.id) {
      draft.value.category = 'other'
    }
  })
}

function submit() {
  const { id, date, notes, category, income } = draft.value
  const value = amount.value

  if (!value || value < 0 || !date) {
    return
  }

  return run(async () => {
    await save({
      id: id || crypto.randomUUID(),
      date,
      notes,
      category,
      cents: income ? value : -value,
    })
    month.value = date.slice(0, 7)
    draft.value = blank()
    search.value = filter.value = ''
  })
}

function edit(row: Transaction) {
  draft.value = {
    ...row,
    income: row.cents > 0,
    amount: String(Math.abs(row.cents) / 100),
  }
}

function erase(row: Transaction) {
  confirmRemove(async () => {
    await remove(row.id)

    if (draft.value.id === row.id) {
      draft.value = blank()
    }
  })
}

function exportRows() {
  return download(
    'finance-' + month.value + '.csv',
    '\uFEFF' +
      csv([
        [l('date'), l('category'), prefs.value.currency, l('notes')],
        ...filtered.value.map((r) => [
          r.date,
          category(r.category).name,
          r.cents / 100,
          r.notes,
        ]),
      ]),
  )
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <input
        type="month"
        :aria-label="l('period')"
        v-model="month"
        @change="month = month || localDate().slice(0, 7)"
      />
    </template>
    <template v-if="ready && settings.ready.value && custom.ready.value">
      <div class="fields">
        <div
          class="panel"
          v-for="k in ['balance', 'income', 'expense'] as const"
          :key="k"
        >
          <small>{{ l(k) }}</small>
          <b class="number text-xl wrap" :class="k">{{ money(stats[k]) }}</b>
        </div>
      </div>
      <details @click="toggleDetails" class="panel">
        <summary class="cursor-pointer">{{ l('settings') }}</summary>
        <form class="line form-line py-4" @submit.prevent="configure">
          <label>
            {{ l('opening') }}
            <input v-model="opening" inputmode="decimal" />
          </label>
          <label>
            {{ l('currency') }}
            <AppSelect
              v-model="currency"
              :disabled="!!rows.length"
              :options="['RUB', 'USD', 'EUR', 'GBP', 'KZT', 'CNY', 'BYN', 'UAH']"
            />
          </label>
          <button :disabled="cents(opening) === null">{{ l('save') }}</button>
        </form>
        <form class="line form-line" @submit.prevent="addCategory">
          <label>
            {{ l('category') }}
            <input :placeholder="l('name')" required v-model.trim="cat.name" />
          </label>
          <div class="tool-field">
            <span>{{ l('icon') }}</span>
            <CategoryIconPicker v-model="cat.icon" />
          </div>
          <label>
            {{ l('color') }}
            <input type="color" v-model="cat.color" />
          </label>
          <button :disabled="!cat.name">{{ l('add') }}</button>
        </form>
        <div v-for="c in custom.rows.value" :key="c.id" class="line row">
          <span>{{ c.icon }} {{ c.name }}</span>
          <small v-if="rows.some((r) => r.category === c.id)">
            {{ l('categoryInUse') }}
          </small>
          <button v-else @click="deleteCategory(c)">{{ l('remove') }}</button>
        </div>
      </details>
      <form class="panel" @submit.prevent="submit">
        <div class="line">
          <h2 class="grow">{{ l('transaction') }}</h2>
          <button
            type="button"
            v-for="key in ['expense', 'income']"
            :key="key"
            :aria-pressed="draft.income === (key === 'income')"
            @click="draft.income = key === 'income'"
          >
            {{ l(key) }}
          </button>
        </div>
        <div class="fields">
          <label>
            {{ l('money') }} · {{ prefs.currency }}
            <input
              v-model="draft.amount"
              required
              inputmode="decimal"
              placeholder="0.00"
            />
          </label>
          <label>
            {{ l('date') }}
            <input v-model="draft.date" required type="date" />
          </label>
          <label>
            {{ l('category') }}
            <AppSelect
              v-model="draft.category"
              :options="
                categories.map((c) => ({ value: c.id, label: c.icon + ' ' + c.name }))
              "
            />
          </label>
        </div>
        <div class="line">
          <input class="grow" v-model="draft.notes" :placeholder="l('notes')" />
          <button class="primary" :disabled="!amount || amount < 0">
            {{ l(draft.id ? 'save' : 'add') }}
          </button>
          <button type="button" v-if="draft.id" @click="draft = blank()">
            {{ l('cancel') }}
          </button>
        </div>
      </form>
      <div class="columns">
        <div class="panel">
          <h2>{{ l('expense') }}</h2>
          <div class="line" v-if="stats.expense">
            <div class="pie" :style="{ background: pie }" />
            <div class="stack grow">
              <div class="line" v-for="[key, v] in stats.groups" :key="key">
                <i
                  class="size-3 rounded-full"
                  :style="{ background: category(key).color }"
                />
                <span class="grow wrap">{{ category(key).name }}</span>
                <b>{{ money(v) }}</b>
              </div>
            </div>
          </div>
          <p v-else class="hint">{{ l('empty') }}</p>
        </div>
        <div class="panel">
          <h2>{{ l('report') }}</h2>
          <div class="line">
            <small class="income">{{ l('income') }}</small>
            <small class="expense">{{ l('expense') }}</small>
          </div>
          <div class="flex justify-between gap-1">
            <div v-for="r in history" :key="r.period" class="text-center flex-1">
              <div class="flex h-24 items-end justify-center gap-1 border-b">
                <div
                  v-for="key in ['income', 'expense'] as const"
                  :key="key"
                  :class="key"
                  :title="r.period + ' · ' + money(r[key])"
                  :style="{
                    height: (r[key] * 100) / r.max + '%',
                    background: 'currentColor',
                    width: '26%',
                  }"
                />
              </div>
              <small>{{ r.period.slice(5) }}</small>
            </div>
          </div>
        </div>
      </div>
      <div class="line">
        <input class="grow" v-model="search" type="search" :placeholder="l('search')" />
        <AppSelect
          :aria-label="l('category')"
          v-model="filter"
          :options="[
            { value: '', label: l('all') },
            ...categories.map((c) => ({ value: c.id, label: c.name })),
          ]"
        />
        <button @click="exportRows">CSV</button>
      </div>
      <div class="panel">
        <p v-if="!filtered.length" class="hint">{{ l('empty') }}</p>
        <div class="line row" v-for="row in filtered" :key="row.id">
          <small>{{ row.date }}</small>
          <div class="grow">
            {{ category(row.category).icon }} {{ category(row.category).name }}
            <p class="hint">{{ row.notes }}</p>
          </div>
          <b class="number" :class="row.cents > 0 ? 'income' : 'expense'">
            {{ money(row.cents) }}
          </b>
          <button @click="edit(row)">{{ l('edit') }}</button>
          <button @click="erase(row)">{{ l('remove') }}</button>
        </div>
      </div>
    </template>
  </ToolPage>
</template>

<style scoped>
.pie {
  width: 125px;
  height: 125px;
  border-radius: 50%;
  mask-image: radial-gradient(transparent 40%, black 41%);
}
.income {
  color: light-dark(#18754c, #64ce9e);
}
.expense {
  color: light-dark(#b43d48, #ff8e93);
}
</style>
