<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowDown,
  ArrowUp,
  ChartSpline,
  Redo2,
  Sigma,
  Table2,
  TextCursorInput,
  Trash2,
  Undo2,
  CircleHelp,
} from '@lucide/vue'
import katex from 'katex'
import 'katex/dist/katex.min.css'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { id, move, useStudio } from '../studio/studio'
import { calculate, type Block, type Notebook } from './model'
import NotebookPlot from './NotebookPlot.vue'
import NotebookTable from './NotebookTable.vue'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const { t, locale } = useI18n()
const { model, read, travel, past, future, beginStep } = useStudio<Notebook>(
  props.initial,
  emit,
)
const sheet = ref<HTMLElement>()
const blocks = computed(() => model.value.blocks)
const active = ref(blocks.value[0]?.id)
const selected = computed(() => blocks.value.find((b) => b.id === active.value))
const help = ref(false)
const types = { formula: Sigma, text: TextCursorInput, table: Table2, plot: ChartSpline }
const kinds = Object.keys(types) as Block['kind'][]
const symbols = [
  ':=',
  '=',
  '×',
  '÷',
  '²',
  '^',
  '√()',
  '_1',
  'π',
  '%',
  'sin()',
  'cos()',
  '[1, 2]',
  '[1, 2; 3, 4]',
]
const output = computed(() =>
  calculate(blocks.value, locale.value === 'ru').map((r) => ({
    ...r,
    html: r.tex
      ? katex.renderToString(r.tex, {
          throwOnError: false,
          strict: 'ignore',
          trust: false,
          maxExpand: 200,
        })
      : '',
  })),
)

defineExpose({ read })

function index() {
  const i = blocks.value.findIndex((b) => b.id === active.value)

  return i < 0 ? blocks.value.length - 1 : i
}

function create(kind: Block['kind'], formula = ''): Block {
  const key = id()

  switch (kind) {
    case 'text':
      return { id: key, kind, text: '' }
    case 'formula':
      return { id: key, kind, formula, unit: '' }
    case 'table':
      return {
        id: key,
        kind,
        name: 'A' + (index() + 2),
        rows: [
          ['', ''],
          ['', ''],
        ],
      }
    case 'plot':
      return {
        id: key,
        kind,
        formula: 'x²',
        from: '-5',
        to: '5',
        degrees: false,
        color: '#4285ee',
      }
  }
}

async function insert(kind: Block['kind'], formula = '') {
  const block = create(kind, formula)
  const at = index() + 1

  beginStep()
  blocks.value.splice(at, 0, block)
  active.value = block.id
  await nextTick()
  const el = sheet.value?.children[at]

  el?.querySelector<HTMLElement>('textarea,input')?.focus()
  el?.scrollIntoView({ block: 'nearest' })
}

function paste(event: ClipboardEvent, i: number) {
  const rows = event.clipboardData?.getData('text/plain').trim().split(/\r?\n/)
  const block = blocks.value[i]

  if (!rows || rows.length <= 1 || block.kind !== 'formula' || block.formula) {
    return
  }

  event.preventDefault()
  beginStep()
  block.formula = rows[0]
  blocks.value.splice(i + 1, 0, ...rows.slice(1).map((row) => create('formula', row)))
}

async function symbol(value: string) {
  if (selected.value?.kind !== 'formula' && selected.value?.kind !== 'plot') {
    await insert('formula')
  }

  const input = sheet.value?.children[index()]?.querySelector<HTMLInputElement>('.expr')

  if (input) {
    const start = input.selectionStart ?? input.value.length
    const end = input.selectionEnd ?? start
    const inner = input.value.slice(start, end)
    const token = value.replace('()', '(' + inner + ')')

    input.focus()
    input.setRangeText(token, start, end, 'end')
    input.dispatchEvent(new Event('input', { bubbles: true }))

    if (!inner && token.endsWith('()')) {
      input.setSelectionRange(start + token.length - 1, start + token.length - 1)
    }
  }
}

function key(event: KeyboardEvent) {
  if (
    event.isComposing ||
    (event.target as HTMLElement).closest('[role=combobox],[role=listbox]')
  ) {
    return
  }

  const kind = kinds[Number(event.key) - 1]

  if (event.altKey && kind) {
    event.preventDefault()

    return insert(kind)
  }

  if (
    event.key === 'Enter' &&
    (event.ctrlKey || event.metaKey || (event.target as HTMLElement).matches('.expr'))
  ) {
    event.preventDefault()

    return insert('formula')
  }
}

function remove(i: number) {
  beginStep()
  blocks.value.splice(i, 1)
  active.value = blocks.value[Math.max(0, i - 1)]?.id
}
</script>

<template>
  <div class="studio notebook" data-quiet @keydown="key">
    <div class="bar">
      <button
        v-for="(icon, kind, i) in types"
        :key="kind"
        :title="'Alt + ' + (i + 1)"
        @click="insert(kind)"
      >
        <component :is="icon" />
        {{ t('sheet.' + kind) }}
      </button>
      <span class="spacer"></span>
      <div class="group-row">
        <button :title="t('undo')" :disabled="!past.length" @click="travel()">
          <Undo2 />
        </button>
        <button :title="t('redo')" :disabled="!future.length" @click="travel(true)">
          <Redo2 />
        </button>
        <button :title="t('sheet.help')" :aria-pressed="help" @click="help = !help">
          <CircleHelp />
        </button>
      </div>
      <div class="symbols">
        <button v-for="s in symbols" :key="s" @mousedown.prevent @click="symbol(s)">
          {{ s }}
        </button>
      </div>
      <small v-if="help">{{ t('sheet.instructions') }}</small>
    </div>
    <div class="viewport">
      <div ref="sheet" class="sheet">
        <section
          v-for="(block, i) in blocks"
          :key="block.id"
          :class="{ active: active === block.id, invalid: output[i].error }"
          @focusin="active = block.id"
          @pointerdown="active = block.id"
        >
          <header>
            <span>{{ i + 1 }}</span>
            <component :is="types[block.kind]" />
            {{ t('sheet.' + block.kind) }}
            <span class="spacer"></span>
            <button :disabled="!i" :title="t('sheet.up')" @click="move(blocks, i, -1)">
              <ArrowUp />
            </button>
            <button
              :disabled="i === blocks.length - 1"
              :title="t('sheet.down')"
              @click="move(blocks, i, 1)"
            >
              <ArrowDown />
            </button>
            <button :title="t('remove')" @click="remove(i)"><Trash2 /></button>
          </header>
          <textarea
            v-if="block.kind === 'text'"
            v-model="block.text"
            :placeholder="t('sheet.text')"
            rows="2"
          ></textarea>
          <NotebookTable
            v-else-if="block.kind === 'table'"
            :model-value="block"
            @insert="insert('formula', $event)"
          />
          <template v-else>
            <div class="expression">
              <span v-if="block.kind === 'plot'">y =</span>
              <input
                v-model="block.formula"
                class="expr"
                :aria-label="t('sheet.formula')"
                :placeholder="t('sheet.example')"
                spellcheck="false"
                @paste="paste($event, i)"
              />
              <input
                v-if="block.kind === 'formula'"
                v-model="block.unit"
                class="unit"
                :aria-label="t('sheet.unit')"
                :placeholder="t('sheet.unit')"
                spellcheck="false"
              />
            </div>
            <div v-if="block.kind === 'plot'" class="group-row">
              <label>
                {{ t('sheet.from') }}
                <input v-model="block.from" />
              </label>
              <label>
                {{ t('sheet.to') }}
                <input v-model="block.to" />
              </label>
              <AppSelect
                v-model="block.degrees"
                :aria-label="t('kit.angle')"
                :options="[
                  { value: false, label: t('kit.radians') },
                  { value: true, label: t('kit.degrees') },
                ]"
              />
              <input type="color" v-model="block.color" :aria-label="t('kit.color')" />
            </div>
            <div v-if="output[i].html" class="result">
              <span v-html="output[i].html"></span>
              <strong v-if="output[i].value">= {{ output[i].value }}</strong>
            </div>
            <NotebookPlot
              v-if="block.kind === 'plot' && output[i].curve"
              :curve="output[i].curve!"
              :color="block.color"
            />
          </template>
          <p v-if="output[i].error" class="problem" role="status">
            {{ t('sheet.' + output[i].error!.kind, { detail: output[i].error!.detail }) }}
          </p>
        </section>
        <button v-if="!blocks.length" @click="insert('formula')">
          + {{ t('sheet.formula') }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.notebook :deep(button),
header,
.expression,
.symbols,
.result {
  display: flex;
  align-items: center;
  gap: 6px;
}
.notebook :deep(svg) {
  width: 15px;
  height: 15px;
}
.symbols {
  width: 100%;
  overflow: auto;
  gap: 4px;
  padding-block: 2px;
}
.symbols button {
  flex: none;
  min-height: 26px;
  padding: 2px 8px;
  white-space: nowrap;
  font-family: Georgia, serif;
  font-size: 15px;
}
.sheet {
  max-width: 950px;
  margin: 16px auto;
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: 10px;
  overflow: hidden;
}
section {
  display: flex;
  flex-direction: column;
  gap: 9px;
  padding: 12px 18px 17px;
  border-left: 3px solid transparent;
}
section + section {
  border-top: 1px solid var(--border);
}
section.active {
  border-left-color: var(--primary);
}
section.invalid {
  border-left-color: var(--destructive);
}
header {
  font-size: 12px;
  color: var(--muted-foreground);
}
header button {
  border: 0;
  padding: 4px;
  min-height: 23px;
  background: transparent;
}
.expr {
  flex: 1;
  font-family: ui-monospace, monospace;
  font-size: 14px;
}
textarea {
  resize: vertical;
  line-height: 1.55;
  field-sizing: content;
  min-height: 56px;
}
.unit {
  width: min(30%, 135px);
}
.group-row label input {
  width: 78px;
}
.result {
  overflow: auto;
  padding: 5px 3px;
  white-space: nowrap;
  font-size: 15px;
  gap: 12px;
}
.result strong {
  color: var(--primary);
  font-weight: 600;
}
.problem {
  color: var(--destructive);
  overflow-wrap: anywhere;
}
</style>
