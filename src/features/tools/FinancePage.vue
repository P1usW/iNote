<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { batchRecords } from '@/api'
import { active } from '../profiles/session'
import FinanceImport from './FinanceImport.vue'
import { nextPayment, type Account, type Scheduled, type Budget } from './financeModel'
import { toggleDetails } from '@/ui/motion'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref, watch } from 'vue'
import { parseDate } from '@internationalized/date'
import { run, report } from '@/ui/feedback'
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
const { t } = useI18n()
const profile = active.value!
const page = ref('Overview')
const accounts = useRecords<Account>('finance_accounts')
const schedules = useRecords<Scheduled>('finance_schedules')
const budgets = useRecords<Budget>('finance_budgets')
const selected = ref('')
const { rows, save, remove, ready, reload } =
  useRecords<Transaction>('finance_transactions')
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
const all = computed<Account[]>(() => [
  {
    id: 'main',
    name: t('finMain'),
    opening: prefs.value.opening,
    type: 'card',
    color: '#329878',
    archived: false,
  },
  ...accounts.rows.value,
])
const options = computed(() => all.value.map((a) => ({ value: a.id, label: a.name })))
const available = computed(() =>
  all.value.filter((a) => !a.archived).map((a) => ({ value: a.id, label: a.name })),
)
const accountName = (id = 'main') => all.value.find((a) => a.id === id)?.name ?? '—'
const stats = computed(() =>
  totals(
    rows.value,
    month.value,
    all.value
      .filter((a) => !selected.value || a.id === selected.value)
      .reduce((sum, a) => sum + a.opening, 0),
    selected.value,
  ),
)
const newAccount = () => ({
  id: '',
  name: '',
  opening: '0',
  type: 'card',
  color: '#329878',
  archived: false,
})
const account = ref(newAccount())
const budget = ref({ category: 'food', limit: '' })
const spending = computed(() => totals(rows.value, month.value, 0).groups)
const limits = computed(() =>
  budgets.rows.value
    .filter((b) => b.month === month.value)
    .map((b) => ({ ...b, spent: spending.value.get(b.category) ?? 0 })),
)
const posting = ref<Scheduled>()
const interval = ref('month')

function saveAccount() {
  const value = cents(account.value.opening)

  if (value === null) {
    return
  }

  return run(async () => {
    await accounts.save({
      ...account.value,
      id: account.value.id || crypto.randomUUID(),
      opening: value,
    })
    account.value = newAccount()
  })
}

function saveBudget() {
  const limit = cents(budget.value.limit)

  if (!limit || limit < 0) {
    return
  }

  const cat = budget.value.category

  return run(async () => {
    await budgets.save({
      id: month.value + '-' + cat,
      month: month.value,
      category: cat,
      limit,
    })
    budget.value.limit = ''
  })
}

async function post(row: Scheduled, entry?: Transaction) {
  await batchRecords(profile, [
    { kind: 'finance_schedules', id: row.id, previous: row, row: nextPayment(row) },
    ...(entry
      ? [
          {
            kind: 'finance_transactions' as const,
            id: entry.id,
            previous: null,
            row: entry,
          },
        ]
      : []),
  ])
  await Promise.all([schedules.reload(), reload()])
  posting.value = undefined
}

function payable(item: Scheduled) {
  return {
    id: crypto.randomUUID(),
    date: item.date,
    account: item.account,
    notes: item.notes,
    cents: item.cents,
    category: item.category,
  }
}

function switchPage(key: string) {
  page.value = key
  draft.value = blank()
  posting.value = undefined
}

const history = computed(() => {
  const date = parseDate((month.value || localDate().slice(0, 7)) + '-01')
  const data = Array.from({ length: 6 }, (_, i) => {
    const period = date
      .subtract({ months: 5 - i })
      .toString()
      .slice(0, 7)

    return { period, ...totals(rows.value, period, 0, selected.value) }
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
        (!selected.value ||
          (r.account ?? 'main') === selected.value ||
          r.to === selected.value) &&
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
  type: 'expense',
  account: available.value.some((o) => o.value === selected.value)
    ? selected.value
    : 'main',
  to: '',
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
  const { id, date, notes, category } = draft.value
  const value = amount.value

  if (!value || value < 0 || !date) {
    return
  }

  return run(async () => {
    const tx = {
      id: id || crypto.randomUUID(),
      date,
      notes,
      account: draft.value.account,
      category: draft.value.type === 'transfer' ? 'other' : category,
      cents: draft.value.type === 'income' ? value : -value,
      ...(draft.value.type === 'transfer' ? { to: draft.value.to } : {}),
    }

    if (page.value === 'Schedule') {
      await schedules.save({ ...tx, interval: interval.value })
    } else if (posting.value) {
      await post(posting.value, tx)
    } else {
      await save(tx)
    }

    month.value = date.slice(0, 7)
    draft.value = blank()
    search.value = filter.value = ''
  })
}

function edit(row: Transaction) {
  draft.value = {
    ...row,
    account: row.account ?? 'main',
    to: row.to ?? '',
    type: row.to ? 'transfer' : row.cents > 0 ? 'income' : 'expense',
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
        [
          l('date'),
          t('finSource'),
          t('finTarget'),
          l('category'),
          prefs.value.currency,
          l('notes'),
        ],
        ...filtered.value.map((r) => [
          r.date,
          accountName(r.account),
          r.to ? accountName(r.to) : '',
          r.to ? t('finTransfer') : category(r.category).name,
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
      <nav class="line">
        <button
          v-for="k in [
            'Overview',
            'Entries',
            'Accounts',
            'Budgets',
            'Schedule',
            'Import',
          ]"
          :key="k"
          :aria-pressed="page === k"
          @click="switchPage(k)"
        >
          {{ t('fin' + k) }}
        </button>
      </nav>
      <FinanceImport
        v-if="page === 'Import'"
        :rows="rows"
        :accounts="available"
        :currency="prefs.currency"
        :categories="categories"
        @saved="reload().catch(report)"
      />
      <template v-if="page === 'Accounts'">
        <div class="fields">
          <article
            class="panel"
            v-for="a in all"
            :key="a.id"
            :style="{ borderLeft: '4px solid ' + a.color }"
          >
            <h2>{{ a.name }}</h2>
            <strong>{{ money(totals(rows, month, a.opening, a.id).balance) }}</strong>
            <small>{{ l('opening') }} · {{ money(a.opening) }}</small>
            <div class="line">
              <button
                @click="
                  () => {
                    selected = a.id
                    switchPage('Entries')
                  }
                "
              >
                {{ t('finEntries') }}
              </button>
              <template v-if="a.id !== 'main'">
                <button @click="account = { ...a, opening: String(a.opening / 100) }">
                  {{ l('edit') }}
                </button>
                <button
                  @click="run(() => accounts.save({ ...a, archived: !a.archived }))"
                >
                  {{ t(a.archived ? 'finRestore' : 'finArchive') }}
                </button>
              </template>
            </div>
          </article>
        </div>
        <form class="panel" @submit.prevent="saveAccount">
          <div class="line">
            <input v-model.trim="account.name" required :placeholder="l('name')" />
            <AppSelect
              v-model="account.type"
              :options="
                ['Card', 'Cash', 'Savings'].map((k) => ({
                  value: k.toLowerCase(),
                  label: t('fin' + k),
                }))
              "
            />
            <label>
              {{ l('opening') }}
              <input v-model="account.opening" inputmode="decimal" />
            </label>
            <input type="color" v-model="account.color" />
            <button
              class="primary"
              :disabled="!account.name || cents(account.opening) === null"
            >
              {{ l('save') }}
            </button>
          </div>
        </form>
      </template>
      <section v-if="page === 'Budgets'" class="panel">
        <form class="line" @submit.prevent="saveBudget">
          <AppSelect
            v-model="budget.category"
            :options="categories.map((c) => ({ value: c.id, label: c.name }))"
          />
          <input
            required
            v-model="budget.limit"
            :placeholder="t('finLimit')"
            inputmode="decimal"
          />
          <button class="primary">{{ l('save') }}</button>
        </form>
        <article class="stack border-t py-3" v-for="b in limits" :key="b.id">
          <div class="line">
            <b class="grow">{{ category(b.category).name }}</b>
            <span>{{ money(b.spent) }} / {{ money(b.limit) }}</span>
            <button @click="confirmRemove(() => budgets.remove(b.id))">
              {{ l('remove') }}
            </button>
          </div>
          <progress class="w-full" :max="b.limit" :value="b.spent"></progress>
          <strong :class="b.spent > b.limit ? 'expense' : 'income'">
            {{ t(b.spent > b.limit ? 'finOver' : 'finLeft') }} ·
            {{ money(Math.abs(b.limit - b.spent)) }}
          </strong>
        </article>
      </section>
      <template v-if="page === 'Overview' || page === 'Entries'">
        <div class="line">
          <AppSelect
            v-model="selected"
            :options="[{ value: '', label: t('finAll') }, ...options]"
          />
        </div>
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
      </template>
      <details
        v-if="page === 'Overview' || page === 'Accounts'"
        @click="toggleDetails"
        class="panel"
      >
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
          <small
            v-if="
              rows.some((r) => r.category === c.id) ||
              budgets.rows.value.some((b) => b.category === c.id) ||
              schedules.rows.value.some((p) => p.category === c.id)
            "
          >
            {{ l('categoryInUse') }}
          </small>
          <button v-else @click="deleteCategory(c)">{{ l('remove') }}</button>
        </div>
      </details>
      <section v-if="page === 'Schedule'" class="panel">
        <h2>{{ t('finPlanned') }}</h2>
        <div
          class="line row"
          v-for="p in [...schedules.rows.value].sort((a, b) =>
            a.date.localeCompare(b.date),
          )"
          :key="p.id"
        >
          <span class="grow">
            {{ p.date }} · {{ accountName(p.account) }} ·
            {{ p.notes || category(p.category).name }}
          </span>
          <b>{{ money(p.cents) }}</b>
          <button @click="run(() => post(p, payable(p)))">{{ t('finPost') }}</button>
          <button @click="run(() => post(p))">{{ t('finSkip') }}</button>
          <button
            @click="
              () => {
                switchPage('Entries')
                posting = p
                edit(payable(p))
              }
            "
          >
            {{ t('finOnce') }}
          </button>
          <button
            @click="
              () => {
                interval = p.interval
                edit(p)
              }
            "
          >
            {{ l('edit') }}
          </button>
          <button @click="confirmRemove(() => schedules.remove(p.id))">
            {{ l('remove') }}
          </button>
        </div>
      </section>
      <form
        v-if="page === 'Entries' || page === 'Schedule'"
        class="panel"
        @submit.prevent="submit"
      >
        <div class="line">
          <label>
            {{ t('finAccount') }}
            <AppSelect
              v-model="draft.account"
              :options="draft.id ? options : available"
            />
          </label>
          <label v-if="draft.type === 'transfer'">
            {{ t('finTarget') }}
            <AppSelect
              v-model="draft.to"
              :options="available.filter((o) => o.value !== draft.account)"
            />
          </label>
          <label v-if="page === 'Schedule'">
            {{ t('recTitle') }}
            <AppSelect
              v-model="interval"
              :options="
                ['Day', 'Week', 'Month', 'Year'].map((k) => ({
                  value: k.toLowerCase(),
                  label: t('rec' + k),
                }))
              "
            />
          </label>
          <b v-if="posting">{{ t('finOnce') }}</b>
        </div>
        <div class="line">
          <h2 class="grow">{{ l('transaction') }}</h2>
          <button
            type="button"
            v-for="key in posting || page === 'Schedule'
              ? ['expense', 'income']
              : ['expense', 'income', 'transfer']"
            :key="key"
            :aria-pressed="draft.type === key"
            @click="draft.type = key"
          >
            {{ key === 'transfer' ? t('finTransfer') : l(key) }}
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
          <label v-if="draft.type !== 'transfer'">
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
          <button
            class="primary"
            :disabled="
              !amount ||
              amount < 0 ||
              (draft.type === 'transfer' && (!draft.to || draft.to === draft.account))
            "
          >
            {{ l(draft.id ? 'save' : 'add') }}
          </button>
          <button type="button" v-if="draft.id" @click="switchPage(page)">
            {{ l('cancel') }}
          </button>
        </div>
      </form>
      <div v-if="page === 'Overview'" class="columns">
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
      <template v-if="page === 'Entries'">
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
              {{ accountName(row.account) }} ·
              {{
                row.to
                  ? '→ ' + accountName(row.to)
                  : category(row.category).icon + ' ' + category(row.category).name
              }}
              <p class="hint">{{ row.notes }}</p>
            </div>
            <b class="number" :class="row.to ? '' : row.cents > 0 ? 'income' : 'expense'">
              {{ money(row.to === selected ? -row.cents : row.cents) }}
            </b>
            <button
              @click="
                () => {
                  posting = undefined
                  edit(row)
                }
              "
            >
              {{ l('edit') }}
            </button>
            <button @click="erase(row)">{{ l('remove') }}</button>
          </div>
        </div>
      </template>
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
