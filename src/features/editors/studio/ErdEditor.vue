<script setup lang="ts">
import { ref, computed } from 'vue'
import { useEventListener } from '@vueuse/core'
import { words as w } from '@/i18n'
import { ask } from '@/ui/pageActions'
import { useStudio, move } from './studio'
import { table, field, generate, parseDDL, type Entity, type Schema } from './erdModel'
import { saveFile, exportArt, svgSource } from './media'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const { model, read, travel, beginStep } = useStudio<Schema>(props.initial, emit)

defineExpose({ read })
const current = ref('')
const selected = ref('')
const sql = ref('')
const panel = ref(false)
const warning = ref('')
const zoom = ref(1)
const svg = ref<SVGSVGElement>()
const entity = computed(() => model.value.tables.find((t) => t.id === current.value))
const column = computed(() => entity.value?.fields.find((f) => f.id === selected.value))
const fields = computed(() =>
  model.value.tables.flatMap((t) =>
    t.fields.map((f, i) => ({ t, f, y: t.y + 62 + i * 34 })),
  ),
)
const links = computed(() =>
  fields.value.flatMap((a) => {
    const b = fields.value.find((b) => b.f.id === a.f.ref)

    if (!b) {
      return []
    }

    const reverse = a.t.x > b.t.x
    const x = a.t.x + (reverse ? 0 : 274)
    const y = b.t.x + (reverse ? 274 : 0)
    const n = reverse ? -58 : 58

    return [
      {
        path:
          'M' +
          x +
          ' ' +
          a.y +
          ' C' +
          (x + n) +
          ' ' +
          a.y +
          ' ' +
          (y - n) +
          ' ' +
          b.y +
          ' ' +
          y +
          ' ' +
          b.y,
        x: x + (reverse ? -22 : 22),
        y: a.y - 6,
        label: a.f.cardinality,
      },
    ]
  }),
)
const width = computed(() => Math.max(940, ...model.value.tables.map((t) => t.x + 340)))
const height = computed(() =>
  Math.max(590, ...model.value.tables.map((t) => t.y + 130 + 34 * t.fields.length)),
)

function add() {
  const t = table(model.value.tables.length)

  model.value.tables.push(t)
  current.value = t.id
  selected.value = t.fields[0].id
}

function addField() {
  const t = entity.value!
  const f = field('field_' + (t.fields.length + 1))

  t.fields.push(f)
  selected.value = f.id
}

function remove(whole = false) {
  const t = entity.value!

  if (whole) {
    model.value.tables.splice(model.value.tables.indexOf(t), 1)
  } else {
    t.fields.splice(t.fields.indexOf(column.value!), 1)
  }

  for (const { f } of fields.value) {
    if (f.ref && !fields.value.some((b) => b.f.id === f.ref)) {
      f.ref = ''
    }
  }
}

type Endpoint = (typeof fields.value)[number]
const wire = ref<{
  source: Endpoint
  target?: Endpoint
  x: number
  y: number
  moved: boolean
}>()
const preview = computed(() => {
  const active = wire.value

  if (!active?.moved) {
    return
  }

  const { source, target } = active
  const side = (target ? target.t.x + 137 : active.x) < source.t.x + 137
  const x = source.t.x + (side ? 0 : 274)
  const end = target ? target.t.x + (side ? 274 : 0) : active.x
  const y = target?.y ?? active.y
  const bend = side ? -48 : 48

  return `M${x} ${source.y} C${x + bend} ${source.y} ${end - bend} ${y} ${end} ${y}`
})

function startWire(e: PointerEvent, id: string) {
  const source = fields.value.find((row) => row.f.id === id)

  if (!source || e.button !== 0 || !e.isPrimary || drag) {
    return
  }

  const origin = e.currentTarget as SVGGElement

  origin.setPointerCapture(e.pointerId)
  wire.value = { source, x: e.clientX, y: e.clientY, moved: false }
}

function aim(e: PointerEvent) {
  const active = wire.value
  const transform = svg.value?.getScreenCTM()

  if (!active || !transform || !e.isPrimary) {
    return
  }

  if (!active.moved && Math.hypot(active.x - e.clientX, active.y - e.clientY) < 5) {
    return
  }

  const point = new DOMPoint(e.clientX, e.clientY).matrixTransform(transform.inverse())
  const id = document
    .elementFromPoint(e.clientX, e.clientY)
    ?.closest('[data-field]')
    ?.getAttribute('data-field')

  active.x = point.x
  active.y = point.y
  active.moved = true
  active.target = fields.value.find((row) => row.f.id === id && id !== active.source.f.id)
}

function connect(e: PointerEvent) {
  aim(e)
  const active = wire.value

  cancelDrag()

  if (
    active?.target &&
    active.moved &&
    fields.value.some((row) => row.f === active.source.f)
  ) {
    const { source, target } = active

    source.f.ref = target.f.id
    current.value = source.t.id
    selected.value = source.f.id
  }
}

function cancelDrag() {
  wire.value = undefined
  drag = undefined
}

let drag: { t: Entity; x: number; y: number } | undefined

function begin(e: PointerEvent, t: Entity) {
  if (e.button !== 0 || !e.isPrimary || wire.value) {
    return
  }

  current.value = t.id
  selected.value = ''
  drag = { t, x: e.clientX - t.x * zoom.value, y: e.clientY - t.y * zoom.value }
}

useEventListener(window, 'pointermove', (e) => {
  if (wire.value && e.buttons) {
    aim(e)
  }

  if (drag && e.buttons) {
    drag.t.x = Math.max(0, (e.clientX - drag.x) / zoom.value)
    drag.t.y = Math.max(0, (e.clientY - drag.y) / zoom.value)
  }
})
useEventListener(window, 'pointerup', (e) => {
  if (e.isPrimary) {
    connect(e)
  }
})
useEventListener(window, 'pointercancel', cancelDrag)
useEventListener(window, 'blur', cancelDrag)
useEventListener(window, 'keydown', (e) => {
  if (e.key === 'Escape') {
    cancelDrag()
  }
})

async function load() {
  warning.value = ''

  try {
    const result = await parseDDL(sql.value, model.value.dialect)

    warning.value = result.warnings.length
      ? w.value.unsupported + ' · ' + result.warnings.join(', ')
      : ''

    if (!result.tables.length) {
      warning.value ||= w.value.invalid

      return
    }

    ask({
      editor: true,
      title: w.value.replace,
      description:
        w.value.report +
        ' · ' +
        result.tables.length +
        ' ' +
        w.value.table +
        ' ' +
        warning.value,
      confirm: w.value.import,
      async submit() {
        model.value.tables = result.tables
        current.value = result.tables[0].id
        panel.value = false
      },
    })
  } catch (e) {
    warning.value = String(e).slice(0, 320)
  }
}

async function loadFile(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0]

  if (f) {
    sql.value = await f.text()
  }
}

function save(format: string) {
  return exportArt('erd', format, [svgSource(svg.value!)])
}
</script>

<template>
  <div class="studio" @pointerdown.capture="beginStep">
    <div class="bar">
      <button class="active" @click="add">+ {{ w.table }}</button>
      <button @click="travel()">↶</button>
      <button @click="travel(true)">↷</button>
      <select v-model="model.dialect">
        <option value="Postgresql">PostgreSQL</option>
        <option>MySQL</option>
        <option>SQLite</option>
      </select>
      <button
        @click="
          () => {
            sql = generate(model)
            panel = true
            warning = ''
          }
        "
      >
        {{ w.export }} SQL
      </button>
      <button
        @click="
          () => {
            sql = ''
            panel = true
            warning = ''
          }
        "
      >
        {{ w.import }} SQL
      </button>
      <small v-if="!panel" class="spacer">{{ w.linkFields }}</small>
      <input
        v-model.number="zoom"
        type="range"
        min=".25"
        max="2"
        step=".05"
        :aria-label="w.zoom"
      />
      <button @click="save('png')">PNG</button>
      <button @click="save('svg')">SVG</button>
    </div>
    <template v-if="panel">
      <div class="bar">
        <input type="file" accept=".sql" @change="loadFile" />
        <button @click="load">{{ w.import }}</button>
        <button @click="saveFile('schema.sql', sql)">{{ w.save }} SQL</button>
        <button @click="panel = false">{{ w.close }}</button>
        <p v-if="warning" class="text-destructive">{{ warning }}</p>
      </div>
      <textarea
        v-model="sql"
        class="flex-1"
        style="font-family: monospace"
        placeholder="CREATE TABLE …"
      />
    </template>
    <div v-else class="area">
      <div class="viewport">
        <svg
          ref="svg"
          class="art"
          :viewBox="'0 0 ' + width + ' ' + height"
          :width="width * zoom"
          :height="height * zoom"
          font-family="Inter,sans-serif"
          font-size="13"
        >
          <g v-for="l in links" :key="l.path">
            <path :d="l.path" fill="none" stroke="#647fa4" stroke-width="2" />
            <text :x="l.x" :y="l.y" fill="#758aaf">{{ l.label }}</text>
          </g>
          <g
            v-for="t in model.tables"
            :key="t.id"
            :transform="'translate(' + t.x + ' ' + t.y + ')'"
          >
            <rect
              width="274"
              :height="50 + 34 * t.fields.length"
              rx="8"
              fill="#fff"
              :stroke="t === entity ? '#3775ca' : '#becada'"
              stroke-width="2"
            />
            <g cursor="move" @pointerdown="begin($event, t)">
              <rect width="274" height="43" rx="7" fill="#274960" />
              <text x="12" y="27" fill="#fff" font-weight="600">
                {{ t.name }}
                <title>{{ t.comment }}</title>
              </text>
            </g>
            <g
              v-for="(f, i) in t.fields"
              :key="f.id"
              :transform="'translate(0 ' + (44 + i * 34) + ')'"
              :data-field="f.id"
              :style="{ cursor: wire?.moved ? 'crosshair' : 'pointer' }"
              @pointerdown="startWire($event, f.id)"
              @click="
                () => {
                  current = t.id
                  selected = f.id
                }
              "
            >
              <rect
                width="274"
                height="34"
                :fill="
                  wire?.target?.f === f
                    ? '#bcead9'
                    : f === column
                      ? '#dcecff'
                      : i % 2
                        ? '#f0f4f9'
                        : '#fff'
                "
              />
              <g data-ui cursor="crosshair">
                <title>{{ w.linkFields }}</title>
                <circle
                  v-for="x in [0, 274]"
                  :key="x"
                  :cx="x"
                  cy="17"
                  r="5"
                  fill="#fff"
                  stroke="#4879aa"
                  stroke-width="2"
                />
              </g>
              <text x="10" y="22" fill="#24796e" font-weight="700">
                {{ f.pk ? 'PK' : f.ref ? 'FK' : f.index ? 'IX' : '' }}
              </text>
              <text x="42" y="22" fill="#24354c">
                {{ f.name.slice(0, 16) }}{{ f.required ? ' *' : '' }}
                <title>{{ f.comment }}</title>
              </text>
              <text x="265" text-anchor="end" y="22" fill="#69758b">
                {{ f.type.slice(0, 14) }}
              </text>
            </g>
          </g>
          <path
            v-if="preview"
            data-ui
            :d="preview"
            fill="none"
            :stroke="wire?.target ? '#158362' : '#3775ca'"
            stroke-dasharray="6 4"
            stroke-width="2.5"
            pointer-events="none"
          />
        </svg>
      </div>
      <aside v-if="entity" class="rail">
        <label>
          {{ w.table }}
          <input v-model="entity.name" />
        </label>
        <label>
          {{ w.comment }}
          <input v-model="entity.comment" />
        </label>
        <div class="group-row">
          <button @click="addField">+ {{ w.field }}</button>
          <button @click="remove(true)">{{ w.remove }} {{ w.table }}</button>
        </div>
        <template v-if="column">
          <label>
            {{ w.field }}
            <input v-model="column.name" />
          </label>
          <label>
            {{ w.columnType }}
            <input v-model="column.type" list="types" />
            <datalist id="types">
              <option
                v-for="s in [
                  'INTEGER',
                  'TEXT',
                  'VARCHAR(255)',
                  'BOOLEAN',
                  'UUID',
                  'DECIMAL(10,2)',
                  'DATE',
                  'TIMESTAMP',
                ]"
                :key="s"
              >
                {{ s }}
              </option>
            </datalist>
          </label>
          <div class="group-row">
            <button @click="move(entity.fields, entity.fields.indexOf(column), -1)">
              ↑
            </button>
            <button @click="move(entity.fields, entity.fields.indexOf(column), 1)">
              ↓
            </button>
          </div>
          <label>
            <input v-model="column.pk" type="checkbox" />
            PRIMARY KEY
          </label>
          <label>
            <input v-model="column.required" type="checkbox" />
            NOT NULL
          </label>
          <label>
            <input v-model="column.unique" type="checkbox" />
            UNIQUE
          </label>
          <label>
            <input v-model="column.index" type="checkbox" />
            {{ w.index }}
          </label>
          <label>
            DEFAULT
            <input v-model="column.default" />
          </label>
          <label>
            FOREIGN KEY
            <select v-model="column.ref">
              <option value="">—</option>
              <option
                v-for="{ t, f } in fields.filter((a) => a.f !== column)"
                :key="f.id"
                :value="f.id"
              >
                {{ t.name }}.{{ f.name }}
              </option>
            </select>
          </label>
          <label v-if="column.ref">
            {{ w.foreignGroup }}
            <input v-model.trim="column.refGroup" placeholder="FK_1" />
          </label>
          <select v-if="column.ref" v-model="column.cardinality">
            <option>N:1</option>
            <option>1:1</option>
            <option>1:N</option>
            <option>N:M</option>
          </select>
          <label>
            {{ w.comment }}
            <input v-model="column.comment" />
          </label>
          <button @click="remove()">{{ w.remove }} {{ w.field }}</button>
        </template>
      </aside>
    </div>
  </div>
</template>
