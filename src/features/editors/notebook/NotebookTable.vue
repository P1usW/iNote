<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { report } from '@/ui/feedback'
import { parseRows } from '../studio/tableModel'
import type { Table } from './model'

const table = defineModel<Table>({ required: true })
const emit = defineEmits<{ insert: [formula: string] }>()
const { t } = useI18n()

function paste(event: ClipboardEvent, y: number, x: number) {
  const text = event.clipboardData?.getData('text/plain')

  if (!text || !/[\t\n;]/.test(text)) {
    return
  }

  const rows = table.value.rows

  event.preventDefault()

  let values: string[][]

  try {
    values = parseRows(text, text.includes('\t') ? '\t' : ';')
  } catch (error) {
    report(error)

    return
  }

  const empty = !x && !y && rows.every((row) => row.every((cell) => !cell))
  const width = values.reduce(
    (w, row) => Math.max(w, x + row.length),
    empty ? 1 : rows[0].length,
  )

  if (empty) {
    rows.splice(0)
  }

  for (const row of rows) {
    while (row.length < width) {
      row.push('')
    }
  }

  values.forEach((row, i) => {
    const target = (rows[y + i] ??= Array(width).fill(''))

    row.forEach((v, j) => {
      target[x + j] = v
    })
  })
}
</script>

<template>
  <div class="group-row">
    <input
      v-model="table.name"
      :placeholder="t('kit.name')"
      :aria-label="t('kit.name')"
      spellcheck="false"
    />
    <button @click="table.rows.push(table.rows[0].map(() => ''))">
      + {{ t('sheet.row') }}
    </button>
    <button @click="table.rows.forEach((row) => row.push(''))">
      + {{ t('kit.column') }}
    </button>
    <button @click="emit('insert', 'flatten(' + table.name + ') =')">
      {{ t('sheet.vector') }}
    </button>
    <button @click="emit('insert', table.name + ' =')">{{ t('sheet.matrix') }}</button>
  </div>
  <div class="grid-wrap">
    <table>
      <thead>
        <tr>
          <th></th>
          <th v-for="(_, x) in table.rows[0]" :key="x">
            {{ x + 1 }}
            <button
              :disabled="table.rows[0].length === 1"
              :title="t('sheet.removeColumn')"
              @click="table.rows.forEach((row) => row.splice(x, 1))"
            >
              ×
            </button>
          </th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, y) in table.rows" :key="y">
          <th>
            {{ y + 1 }}
            <button
              :disabled="table.rows.length === 1"
              :title="t('sheet.removeRow')"
              @click="table.rows.splice(y, 1)"
            >
              ×
            </button>
          </th>
          <td v-for="(_, x) in row" :key="x">
            <input
              v-model="row[x]"
              :aria-label="y + 1 + ', ' + (x + 1)"
              spellcheck="false"
              @paste="paste($event, y, x)"
            />
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.grid-wrap {
  overflow: auto;
  max-height: 300px;
}
table {
  border-collapse: collapse;
}
th {
  white-space: nowrap;
  color: var(--muted-foreground);
  font-weight: 500;
  padding: 0 6px;
}
th button {
  padding: 0 4px;
  min-height: 20px;
  border: 0;
}
td {
  border: 1px solid var(--border);
}
td input {
  border: 0;
  width: 90px;
  border-radius: 0;
}
.group-row input {
  width: 110px;
}
</style>
