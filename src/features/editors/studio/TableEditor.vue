<script setup lang="ts">
import { computed, ref } from 'vue'
import { useEventListener } from '@vueuse/core'
import {
  DropdownMenuRoot,
  DropdownMenuPortal,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from 'reka-ui'
import {
  Scissors,
  Copy,
  ClipboardPaste,
  Trash2,
  Eraser,
  ArrowUpToLine,
  ArrowDownToLine,
  ArrowLeftToLine,
  ArrowRightToLine,
  ArrowUpAZ,
  ArrowDownZA,
  Settings2,
} from '@lucide/vue'
import { words as w } from '@/i18n'
import { csv } from '../../tools/devModel'
import { ask } from '@/ui/pageActions'
import { report } from '@/ui/feedback'
import { id, move, useStudio } from './studio'
import { saveFile } from './media'
import {
  kinds,
  letters,
  parseRows,
  clipboardRows,
  values,
  type Table,
  type Row,
  type Column,
} from './tableModel'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const { model, read, travel, beginStep } = useStudio<Table>(props.initial, emit)

defineExpose({ read })
const current = ref('')
const col = computed(() => model.value.columns.find((c) => c.id === current.value))
const search = ref('')
const filters = ref<Record<string, string>>({})
const order = ref('')
const desc = ref(false)
const input = ref<HTMLInputElement>()
const cell = computed(() => {
  const snapshot = read()

  return values(JSON.parse(snapshot))
})
const rows = computed(() => {
  const result = model.value.rows.filter(
    (r) =>
      model.value.columns.every((c) =>
        cell
          .value(r, c)
          .toLowerCase()
          .includes((filters.value[c.id] ?? '').toLowerCase()),
      ) &&
      model.value.columns.some((c) =>
        cell.value(r, c).toLowerCase().includes(search.value.toLowerCase()),
      ),
  )
  const sort = model.value.columns.find((c) => c.id === order.value)

  if (sort) {
    result.sort(
      (a, b) =>
        (desc.value ? -1 : 1) *
        (['number', 'money', 'formula'].includes(sort.kind)
          ? Number(cell.value(a, sort)) - Number(cell.value(b, sort))
          : cell
              .value(a, sort)
              .localeCompare(cell.value(b, sort), undefined, { numeric: true })),
    )
  }

  return result
})
const anchor = ref([0, 0])
const edge = ref([0, 0])
const within = (i: number, n: number) =>
  i >= Math.min(anchor.value[n], edge.value[n]) &&
  i <= Math.max(anchor.value[n], edge.value[n])

const sheet = ref<HTMLTableElement>()
const menu = ref<{
  anchor: { getBoundingClientRect(): DOMRect }
  type: 'row' | 'column' | 'cell'
  column: Column
}>()
const firstRow = computed(() => Math.min(anchor.value[0], edge.value[0]))
const firstColumn = computed(() => Math.min(anchor.value[1], edge.value[1]))
const markedRows = computed(() => rows.value.filter((_, i) => within(i, 0)))
const markedColumns = computed(() => model.value.columns.filter((_, j) => within(j, 1)))
const multiple = computed(
  () => markedRows.value.length > 1 || markedColumns.value.length > 1,
)
let dragging = false

function select(i = 0, j = 0) {
  anchor.value = [i, j]
  edge.value = [i, j]
}

function focusSheet() {
  sheet.value?.focus({ preventScroll: true })
}

function mark(e: MouseEvent, i: number, j: number) {
  if (e.button !== 0) {
    if (e.button === 2) {
      e.preventDefault()
    }

    return
  }

  dragging = true

  if (e.shiftKey) {
    e.preventDefault()
    edge.value = [i, j]
    focusSheet()
  } else {
    select(i, j)

    if ((e.target as Element).matches('select:not([multiple])')) {
      // Defer opening the picker until a click so a drag can start here.
      e.preventDefault()
    }
  }
}

function extend(e: MouseEvent, i: number, j: number) {
  if (dragging && (e.buttons & 1) !== 0) {
    edge.value = [i, j]
    focusSheet()
    window.getSelection()?.removeAllRanges()
  }
}

function stopDrag() {
  dragging = false
}

useEventListener(window, 'mouseup', stopDrag)
useEventListener(window, 'blur', stopDrag)
useEventListener(window, 'pointercancel', stopDrag)

function openChoice(e: MouseEvent) {
  if (!multiple.value) {
    const field = e.target as HTMLSelectElement

    field.focus()
    field.showPicker?.()
  }
}

function context(e: MouseEvent, i: number, j: number) {
  stopDrag()
  const type = i < 0 ? 'column' : j < 0 ? 'row' : 'cell'

  if (type !== 'cell' || !within(i, 0) || !within(j, 1)) {
    select(Math.max(0, i), Math.max(0, j))
    edge.value = [
      i < 0 ? Math.max(0, rows.value.length - 1) : i,
      j < 0 ? model.value.columns.length - 1 : j,
    ]
  }

  const rect = new DOMRect(e.clientX, e.clientY, 0, 0)

  menu.value = {
    type,
    column: model.value.columns[Math.max(0, j)],
    anchor: { getBoundingClientRect: () => rect },
  }
}

function insertRow(below: boolean) {
  const target = below ? markedRows.value.at(-1) : markedRows.value[0]

  if (!target) {
    return
  }

  const index = model.value.rows.indexOf(target) + Number(below)
  const row = { id: id(), cells: {} }

  beginStep()
  model.value.rows.splice(index, 0, row)
  const visible = rows.value.findIndex((r) => r.id === row.id)

  if (visible >= 0) {
    select(visible, firstColumn.value)
  }
}

function insertColumn(right: boolean) {
  const index = firstColumn.value + (right ? markedColumns.value.length : 0)

  beginStep()
  addColumn(w.value.column, index)
  select(firstRow.value, index)
}

function deleteRange(columns: boolean) {
  beginStep()

  if (columns) {
    if (markedColumns.value.length === model.value.columns.length) {
      return
    }

    for (const column of markedColumns.value) {
      removeColumn(column)
    }
  } else {
    const ids = new Set(markedRows.value.map((r) => r.id))

    model.value.rows = model.value.rows.filter((r) => !ids.has(r.id))
  }

  select(
    Math.max(0, Math.min(firstRow.value, rows.value.length - 1)),
    Math.min(firstColumn.value, model.value.columns.length - 1),
  )
}

function setContents(targets: Row[], columns: Column[], value: string) {
  beginStep()

  for (const row of targets) {
    for (const c of columns) {
      if (c.kind !== 'formula') {
        row.cells[c.id] = value
      }
    }
  }
}

function clearRange() {
  setContents(markedRows.value, markedColumns.value, '')
}

function rangeText() {
  return clipboardRows(
    markedRows.value.map((r) => markedColumns.value.map((c) => cell.value(r, c))),
  )
}

async function copy(cut = false) {
  const targets = markedRows.value
  const columns = markedColumns.value

  try {
    await navigator.clipboard.writeText(rangeText())

    if (cut) {
      setContents(targets, columns, '')
    }
  } catch (error) {
    report(error)
  }
}

function insertText(text: string, i = firstRow.value, j = firstColumn.value) {
  if (!text) {
    return
  }

  try {
    const data = parseRows(text, '\t')

    if (data.length === 1 && data[0].length === 1 && multiple.value) {
      setContents(markedRows.value, markedColumns.value, data[0][0])
    } else {
      beginStep()
      paste(data, i, j)
    }
  } catch (error) {
    report(error)
  }
}

async function pasteRange() {
  try {
    insertText(await navigator.clipboard.readText())
  } catch (error) {
    report(error)
  }
}

useEventListener(window, 'paste', (e) => {
  if (document.activeElement === sheet.value && !e.defaultPrevented) {
    onPaste(e)
  }
})

function onPaste(e: ClipboardEvent) {
  if ((e.target as Element)?.closest?.('thead')) {
    return
  }

  const text = e.clipboardData?.getData('text/plain')

  if (
    !text ||
    (!multiple.value && e.target instanceof HTMLInputElement && !/[\t\n]/.test(text))
  ) {
    return
  }

  e.preventDefault()
  insertText(text)
}

function onKey(e: KeyboardEvent) {
  if (e.altKey || e.isComposing) {
    return
  }

  const command = e.ctrlKey || e.metaKey
  const field = e.target

  if (field !== sheet.value) {
    // Keep native shortcuts when editing a substring or a column filter.
    if (
      !(field instanceof HTMLInputElement) ||
      !field.closest('tbody') ||
      field.selectionStart !== field.selectionEnd ||
      !command ||
      !['KeyC', 'KeyX'].includes(e.code)
    ) {
      return
    }
  }

  if (command && ['KeyC', 'KeyX'].includes(e.code)) {
    e.preventDefault()

    return copy(e.code === 'KeyX')
  }

  if (command && e.code === 'KeyZ') {
    e.preventDefault()
    travel(e.shiftKey)
  } else if (e.key === 'Delete' || e.key === 'Backspace') {
    e.preventDefault()
    clearRange()
  }
}

function sortColumn(c: Column, descending: boolean) {
  order.value = c.id
  desc.value = descending
}

function addColumn(name = w.value.column, at = model.value.columns.length) {
  const c: Column = { id: id(), name, kind: 'text', options: '', width: 170, formula: '' }

  model.value.columns.splice(at, 0, c)

  return c.id
}

function addRow() {
  model.value.rows.push({ id: id(), cells: {} })
}

function paste(data: string[][], i = 0, j = 0) {
  const target = [...rows.value]

  i = Math.min(i, target.length)
  j = Math.min(j, model.value.columns.length - 1)

  for (const [offset, fields] of data.entries()) {
    if (!target[i + offset]) {
      addRow()
      target.push(model.value.rows.at(-1)!)
    }

    for (const [k, text] of fields.entries()) {
      if (!model.value.columns[j + k]) {
        addColumn()
      }

      const c = model.value.columns[j + k]

      if (c.kind !== 'formula') {
        target[i + offset].cells[c.id] = text
      }
    }
  }
}

async function load(e: Event) {
  const field = e.target as HTMLInputElement
  const file = field.files?.[0]

  if (!file) {
    return
  }

  field.value = ''

  try {
    const [names, ...data] = parseRows(await file.text())

    if (!names?.length) {
      return
    }

    ask({
      editor: true,
      title: w.value.replace,
      confirm: w.value.import,
      async submit() {
        model.value = {
          version: 1,
          columns: names.map((name) => ({
            id: id(),
            name,
            options: '',
            width: 170,
            formula: '',
            kind: 'text',
          })),
          rows: [],
        }
        filters.value = {}
        search.value = ''
        order.value = ''
        select()
        paste(data)
      },
    })
  } catch (err) {
    report(err)
  }
}

function exportCsv() {
  const cols = model.value.columns

  return saveFile(
    'table.csv',
    csv([
      cols.map((c) => c.name),
      ...rows.value.map((r) => cols.map((c) => cell.value(r, c))),
    ]),
  )
}

function removeColumn(column: Column) {
  model.value.columns.splice(model.value.columns.indexOf(column), 1)

  for (const row of model.value.rows) {
    delete row.cells[column.id]
  }

  delete filters.value[column.id]

  if (order.value === column.id) {
    order.value = ''
  }

  current.value = ''
}

function remove(row: Row) {
  model.value.rows.splice(model.value.rows.indexOf(row), 1)
}

function total(c: Column) {
  if (!['number', 'formula', 'money'].includes(c.kind)) {
    return ''
  }

  return +rows.value.reduce((a, r) => a + Number(cell.value(r, c) || 0), 0).toFixed(6)
}

function choices(c: Column) {
  return c.options
    .split(',')
    .map((o) => o.trim())
    .filter(Boolean)
}

function multi(e: Event, row: Row, c: Column) {
  row.cells[c.id] = Array.from(
    (e.target as HTMLSelectElement).selectedOptions,
    (o) => o.value,
  ).join(',')
}
</script>

<template>
  <div class="studio" @pointerdown.capture="beginStep">
    <div class="bar">
      <button class="active" @click="addRow">+ {{ w.row }}</button>
      <button @click="current = addColumn()">+ {{ w.column }}</button>
      <input v-model="search" :placeholder="w.search" style="width: 145px" />
      <button
        @click="
          () => {
            filters = {}
            order = ''
            search = ''
          }
        "
      >
        {{ w.reset }}
      </button>
      <button :title="w.rangeHelp" @click="copy()">{{ w.copyRange }}</button>
      <button :title="w.undo" @click="travel()">↶</button>
      <button :title="w.redo" @click="travel(true)">↷</button>
      <span class="spacer" />
      <input ref="input" type="file" accept=".csv,.tsv" hidden @change="load" />
      <button @click="input?.click()">{{ w.import }} CSV</button>
      <button @click="exportCsv">{{ w.export }} CSV</button>
    </div>
    <div class="area">
      <div class="viewport">
        <table
          ref="sheet"
          class="sheet"
          tabindex="-1"
          @keydown="onKey"
          @paste="onPaste"
          @dragstart.prevent
        >
          <thead>
            <tr>
              <th>#</th>
              <th
                v-for="(c, j) in model.columns"
                :key="c.id"
                @contextmenu.prevent="context($event, -1, j)"
                :style="{ minWidth: c.width + 'px', width: c.width + 'px' }"
              >
                <div class="group-row">
                  <button class="spacer" @click="current = c.id">
                    {{ letters(j) }} · {{ c.name }} ⚙
                  </button>
                  <button
                    @click="
                      () => {
                        desc = order === c.id ? !desc : false
                        order = c.id
                      }
                    "
                  >
                    {{ order === c.id ? (desc ? '↓' : '↑') : '↕' }}
                  </button>
                </div>
                <input v-model="filters[c.id]" :placeholder="w.filter" />
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(r, i) in rows" :key="r.id">
              <td @contextmenu.prevent="context($event, i, -1)">
                <div class="group-row">
                  {{ i + 1 }}
                  <button
                    :disabled="!!order || i === 0"
                    @click="move(model.rows, model.rows.indexOf(r), -1)"
                  >
                    ↑
                  </button>
                  <button
                    :disabled="!!order || i === rows.length - 1"
                    @click="move(model.rows, model.rows.indexOf(r), 1)"
                  >
                    ↓
                  </button>
                  <button :title="w.remove" @click="remove(r)">×</button>
                </div>
              </td>
              <td
                v-for="(c, j) in model.columns"
                :key="c.id"
                :class="{ marked: within(i, 0) && within(j, 1) }"
                @mousedown="mark($event, i, j)"
                @mouseenter="extend($event, i, j)"
                @contextmenu.prevent="context($event, i, j)"
                @focusin="!dragging && select(i, j)"
              >
                <output v-if="c.kind === 'formula'">{{ cell(r, c) }}</output>
                <input
                  v-else-if="c.kind === 'check'"
                  v-model="r.cells[c.id]"
                  type="checkbox"
                  true-value="1"
                  false-value="0"
                />
                <select
                  v-else-if="c.kind === 'choice'"
                  @click="openChoice"
                  v-model="r.cells[c.id]"
                  :style="{
                    color: 'hsl(' + choices(c).indexOf(r.cells[c.id]) * 73 + ' 62% 45%)',
                  }"
                >
                  <option value="">—</option>
                  <option v-for="s in choices(c)" :key="s">{{ s }}</option>
                </select>
                <select
                  v-else-if="c.kind === 'multi'"
                  multiple
                  :value="r.cells[c.id]?.split(',') ?? []"
                  @change="multi($event, r, c)"
                >
                  <option
                    v-for="(s, n) in choices(c)"
                    :key="s"
                    :style="{ color: 'hsl(' + n * 73 + ' 62% 45%)' }"
                  >
                    {{ s }}
                  </option>
                </select>
                <input
                  v-else
                  :type="
                    c.kind === 'number' || c.kind === 'money'
                      ? 'number'
                      : c.kind === 'date'
                        ? 'date'
                        : c.kind === 'url'
                          ? 'url'
                          : 'text'
                  "
                  :step="c.kind === 'money' ? '0.01' : 'any'"
                  :value="r.cells[c.id]"
                  @input="r.cells[c.id] = ($event.target as HTMLInputElement).value"
                />
              </td>
            </tr>
          </tbody>
          <tfoot>
            <tr>
              <th>{{ w.total }} · {{ rows.length }}</th>
              <th v-for="c in model.columns" :key="c.id">{{ total(c) }}</th>
            </tr>
          </tfoot>
        </table>
      </div>
      <aside v-if="col" class="rail">
        <div class="group-row">
          <strong class="spacer">{{ w.column }}</strong>
          <button @click="current = ''">×</button>
        </div>
        <label>
          {{ w.name }}
          <input v-model="col.name" />
        </label>
        <label>
          {{ w.kind }}
          <select v-model="col.kind">
            <option v-for="k in kinds" :key="k" :value="k">{{ w[k] }}</option>
          </select>
        </label>
        <label v-if="['multi', 'choice'].includes(col.kind)">
          {{ w.options }}
          <input v-model="col.options" />
        </label>
        <label v-if="col.kind === 'formula'">
          {{ w.formula }}
          <input v-model="col.formula" placeholder="=A*B" />
          <small>SUM(A) · AVG(A) · MIN(A) · MAX(A) · COUNT(A)</small>
        </label>
        <label>
          {{ w.width }} · {{ col.width }}
          <input v-model.number="col.width" type="range" min="60" max="900" />
        </label>
        <div class="group-row">
          <button @click="move(model.columns, model.columns.indexOf(col), -1)">←</button>
          <button @click="move(model.columns, model.columns.indexOf(col), 1)">→</button>
        </div>
        <button :disabled="model.columns.length === 1" @click="removeColumn(col)">
          {{ w.remove }}
        </button>
      </aside>
    </div>
    <DropdownMenuRoot :open="!!menu" :modal="false" @update:open="menu = undefined">
      <DropdownMenuPortal v-if="menu">
        <DropdownMenuContent
          class="item-menu"
          :reference="menu.anchor"
          align="start"
          :side-offset="3"
          :collision-padding="6"
          @close-auto-focus.prevent="focusSheet"
        >
          <DropdownMenuItem :disabled="!markedRows.length" @select="copy(true)">
            <Scissors />
            {{ $t('cut') }}
            <kbd>Ctrl+X</kbd>
          </DropdownMenuItem>
          <DropdownMenuItem :disabled="!markedRows.length" @select="copy()">
            <Copy />
            {{ w.copy }}
            <kbd>Ctrl+C</kbd>
          </DropdownMenuItem>
          <DropdownMenuItem @select="pasteRange">
            <ClipboardPaste />
            {{ $t('paste') }}
            <kbd>Ctrl+V</kbd>
          </DropdownMenuItem>
          <DropdownMenuItem :disabled="!markedRows.length" @select="clearRange">
            <Eraser />
            {{ w.clearCells }}
            <kbd>Del</kbd>
          </DropdownMenuItem>
          <DropdownMenuSeparator class="menu-divider" />
          <template v-if="menu.type !== 'column'">
            <DropdownMenuItem :disabled="!!order" @select="insertRow(false)">
              <ArrowUpToLine />
              {{ w.insertAbove }}
            </DropdownMenuItem>
            <DropdownMenuItem :disabled="!!order" @select="insertRow(true)">
              <ArrowDownToLine />
              {{ w.insertBelow }}
            </DropdownMenuItem>
          </template>
          <template v-if="menu.type !== 'row'">
            <DropdownMenuItem @select="insertColumn(false)">
              <ArrowLeftToLine />
              {{ w.insertLeft }}
            </DropdownMenuItem>
            <DropdownMenuItem @select="insertColumn(true)">
              <ArrowRightToLine />
              {{ w.insertRight }}
            </DropdownMenuItem>
            <DropdownMenuSeparator class="menu-divider" />
            <DropdownMenuItem @select="sortColumn(menu.column, false)">
              <ArrowUpAZ />
              {{ w.sortAsc }}
            </DropdownMenuItem>
            <DropdownMenuItem @select="sortColumn(menu.column, true)">
              <ArrowDownZA />
              {{ w.sortDesc }}
            </DropdownMenuItem>
            <DropdownMenuItem @select="current = menu.column.id">
              <Settings2 />
              {{ w.editColumn }}
            </DropdownMenuItem>
          </template>
          <DropdownMenuSeparator class="menu-divider" />
          <DropdownMenuItem
            v-if="menu.type !== 'column'"
            class="menu-delete"
            @select="deleteRange(false)"
          >
            <Trash2 />
            {{ w.deleteRows }}
          </DropdownMenuItem>
          <DropdownMenuItem
            v-if="menu.type !== 'row'"
            :disabled="markedColumns.length === model.columns.length"
            class="menu-delete"
            @select="deleteRange(true)"
          >
            <Trash2 />
            {{ w.deleteColumns }}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenuPortal>
    </DropdownMenuRoot>
  </div>
</template>

<style scoped>
.sheet {
  outline: none;
  user-select: none;
  border-spacing: 0;
  border-collapse: separate;
  background: var(--background);
  width: max-content;
}
.sheet :is(th, td):first-child {
  width: 140px;
}
.sheet :is(th, td) {
  border-bottom: 1px solid var(--border);
  border-right: 1px solid var(--border);
  padding: 3px 6px;
  min-width: 130px;
  text-align: left;
}
.sheet :is(thead, tfoot) {
  position: sticky;
  z-index: 1;
  background: var(--card);
}
thead {
  top: 0;
}
tfoot {
  bottom: 0;
}
.sheet :is(input:not([type='checkbox']), select) {
  width: 100%;
  border: 0;
  background: transparent;
}
.sheet button {
  padding: 2px 6px;
  border: 0;
  background: transparent;
}
.sheet .marked {
  background: color-mix(in srgb, #479ced 12%, transparent);
  box-shadow: inset 0 0 0 1px #579cd9;
}
</style>
