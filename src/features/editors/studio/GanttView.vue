<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useEventListener } from '@vueuse/core'
import { words as w } from '@/i18n'
import {
  canBlock,
  day,
  iso,
  moveTask,
  overdue,
  setDate,
  currentDay,
  type Link,
  type Task,
} from './planModel'
import { exportArt, svgSource } from './media'
import TaskFields from './TaskFields.vue'
import './studio.css'

const props = defineProps<{
  tasks: Task[]
  links: Link[]
  board?: boolean
  focusTask?: number
  allTasks?: Task[]
}>()
const emit = defineEmits<{ remove: [n: number]; open: [n: number] }>()
const zoom = ref(28)
const chart = ref<SVGSVGElement>()
const selected = ref<number>()
const fold = ref<number[]>([])
const row = computed(() => props.tasks.find((t) => t.number === selected.value))
const first = (t: Task) => t.start || t.due || ''
const last = (t: Task) => t.due || t.start || ''
const today = day(currentDay())
const displayed = ref<{ from: number; to: number }>()
const range = computed(() => {
  const dates = props.tasks
    .flatMap((t) => [first(t), last(t)])
    .filter(Boolean)
    .map(day)
  const from = dates.length ? Math.min(...dates) - 2 : today - 3
  const to = dates.length ? Math.max(...dates) + 6 : today + 20

  return {
    from: Math.min(from, displayed.value?.from ?? from),
    to: Math.max(to, displayed.value?.to ?? to),
  }
})
const step = computed(() =>
  Math.min(zoom.value, 26000 / (range.value.to - range.value.from + 1)),
)
const x = (n: number) => 236 + (n - range.value.from) * step.value
const list = computed(() => {
  const result: { task: Task; depth: number }[] = []
  const ids = new Set(props.tasks.map((t) => t.number))

  function walk(parent: number, depth: number) {
    for (const task of props.tasks.filter(
      (t) => (t.parent && ids.has(t.parent) ? t.parent : 0) === parent,
    )) {
      result.push({ task, depth })

      if (!fold.value.includes(task.number)) {
        walk(task.number, depth + 1)
      }
    }
  }

  walk(0, 0)

  return result
})
const width = computed(() => Math.max(800, x(range.value.to + 1)))
const height = computed(() => Math.max(220, 48 + list.value.length * 44))

watch(
  () => props.focusTask,
  async (number) => {
    if (!number || !props.tasks.some((t) => t.number === number)) {
      return
    }

    fold.value = []
    selected.value = number
    await nextTick()
    chart.value?.querySelector(`[data-task="${number}"]`)?.scrollIntoView({
      block: 'center',
      inline: 'nearest',
    })
  },
  { immediate: true },
)
const ticks = computed(() => {
  const days =
    step.value >= 24 ? 1 : step.value >= 6 ? 7 : Math.max(30, Math.ceil(72 / step.value))

  return Array.from(
    { length: Math.ceil((width.value - 236) / (step.value * days)) },
    (_, i) => range.value.from + i * days,
  )
})

function label(n: number) {
  const date = iso(n)

  return step.value >= 24 ? date.slice(8) : date.slice(5)
}

const lines = computed(() =>
  props.links.flatMap((l) => {
    const a = list.value.findIndex((t) => t.task.number === l.source)
    const b = list.value.findIndex((t) => t.task.number === l.target)

    if (
      l.kind !== 'blocks' ||
      a < 0 ||
      b < 0 ||
      !last(list.value[a].task) ||
      !first(list.value[b].task)
    ) {
      return []
    }

    const x1 = x(day(last(list.value[a].task)) + 1)
    const x2 = x(day(first(list.value[b].task)))

    return [
      'M' +
        x1 +
        ' ' +
        (66 + a * 44) +
        ' h8 V' +
        (86 + a * 44) +
        ' H' +
        (x2 - 8) +
        ' V' +
        (66 + b * 44) +
        ' h8',
    ]
  }),
)
let drag:
  | { task: Task; start: string; due: string; pos: number; size: number; resize: boolean }
  | undefined

function begin(e: PointerEvent, task: Task, resize = false) {
  selected.value = task.number
  displayed.value = { ...range.value }
  drag = {
    task,
    start: first(task),
    due: last(task),
    pos: e.clientX,
    size: step.value,
    resize,
  }
}

useEventListener(window, 'pointermove', (e) => {
  if (!drag || !e.buttons) {
    return
  }

  const { task, pos, size, start, due, resize } = drag
  const delta = Math.round((e.clientX - pos) / size)

  if (resize) {
    setDate(task, 'due', iso(Math.max(day(start), day(due) + delta)))
  } else {
    task.start = iso(day(start) + delta)
    task.due = iso(day(due) + delta)
  }
})
useEventListener(window, 'pointerup', () => {
  drag = undefined
})

function toggle(n: number) {
  fold.value = fold.value.includes(n)
    ? fold.value.filter((i) => i !== n)
    : [...fold.value, n]
}

function dependency(n: number) {
  const target = row.value!.number
  const links = props.links
  const index = links.findIndex(
    (l) => l.source === n && l.target === target && l.kind === 'blocks',
  )

  if (index >= 0) {
    links.splice(index, 1)
  } else if (canBlock(links, n, target)) {
    links.push({ source: n, target, kind: 'blocks' })
  }
}

function save(format: string) {
  return exportArt('gantt', format, [svgSource(chart.value!)])
}
</script>

<template>
  <div class="studio">
    <div class="bar">
      <button
        v-for="(k, i) in ['day', 'week', 'month'] as const"
        :key="k"
        :aria-pressed="zoom === [28, 10, 3][i]"
        @click="zoom = [28, 10, 3][i]"
      >
        {{ w[k] }}
      </button>
      <small>{{ iso(range.from) }} — {{ iso(range.to) }}</small>
      <span class="spacer" />
      <button @click="save('png')">PNG</button>
      <button @click="save('pdf')">PDF</button>
    </div>
    <div class="area">
      <div class="viewport">
        <svg
          ref="chart"
          class="art"
          :viewBox="'0 0 ' + width + ' ' + height"
          :width="width"
          :height="height"
          font-family="Inter, sans-serif"
          font-size="12"
        >
          <defs>
            <marker
              id="gantt-head"
              markerWidth="7"
              markerHeight="7"
              refX="6"
              refY="3"
              orient="auto"
            >
              <path d="M0 0 L6 3 L0 6Z" fill="#62708c" />
            </marker>
          </defs>
          <rect width="100%" height="100%" fill="#ffffff" />
          <rect width="100%" height="42" fill="#edf1f7" />
          <text x="16" y="26" fill="#34415c" font-weight="600">{{ w.task }}</text>
          <g v-for="n in ticks" :key="n">
            <line :x1="x(n)" :x2="x(n)" y1="0" :y2="height" stroke="#e8ecf1" />
            <text :x="x(n) + 5" y="26" fill="#44526b">{{ label(n) }}</text>
          </g>
          <line
            :x1="x(today)"
            :x2="x(today)"
            y1="0"
            :y2="height"
            stroke="#eb7454"
            stroke-width="2"
          />
          <g
            v-for="({ task: t, depth }, i) in list"
            :key="t.number"
            :data-task="t.number"
            :transform="'translate(0 ' + (44 + i * 44) + ')'"
            cursor="pointer"
            @click="selected = t.number"
            @dblclick="board && emit('open', t.number)"
          >
            <rect
              width="100%"
              height="43"
              :fill="selected === t.number ? '#e4f0ff' : 'transparent'"
            />
            <path :d="'M0 43 H' + width" stroke="#e8ecf1" />
            <text x="8" y="26" @click.stop="toggle(t.number)">
              {{
                tasks.some((a) => a.parent === t.number)
                  ? fold.includes(t.number)
                    ? '▶'
                    : '▼'
                  : ''
              }}
            </text>
            <text :x="26 + Math.min(55, depth * 13)" y="26" fill="#233042">
              {{ t.title.slice(0, Math.max(12, 24 - depth * 2)) }}
              <title>{{ t.title }}</title>
            </text>
            <template v-if="first(t)">
              <g
                :transform="'translate(' + x(day(first(t))) + ' 10)'"
                :fill="t.done ? '#409678' : overdue(t) ? '#d4644a' : '#537ec8'"
                cursor="grab"
                @pointerdown="begin($event, t)"
              >
                <path v-if="t.milestone" d="M0 0 L12 12 L0 24 L-12 12Z" />
                <template v-else>
                  <rect
                    rx="5"
                    height="24"
                    :width="Math.max(5, (day(last(t)) - day(first(t)) + 1) * step)"
                    opacity=".55"
                  />
                  <rect
                    rx="5"
                    height="24"
                    :width="
                      ((day(last(t)) - day(first(t)) + 1) * step * (t.progress ?? 0)) /
                      100
                    "
                  />
                  <rect
                    :x="(day(last(t)) - day(first(t)) + 1) * step - 4"
                    y="0"
                    width="6"
                    height="24"
                    cursor="ew-resize"
                    @pointerdown.stop="begin($event, t, true)"
                  />
                </template>
              </g>
              <text :x="x(day(last(t)) + 1) + 12" y="26" fill="#465673">
                {{ t.progress ?? 0 }}%
              </text>
            </template>
            <text
              v-else
              x="255"
              y="26"
              fill="#738097"
              @dblclick.stop="moveTask(t, currentDay())"
            >
              {{ w.unscheduled }}
            </text>
          </g>
          <path
            v-for="d in lines"
            :key="d"
            :d="d"
            stroke="#62708c"
            fill="none"
            marker-end="url(#gantt-head)"
            pointer-events="none"
          />
        </svg>
      </div>
      <aside v-if="row" class="rail">
        <button @click="selected = undefined">{{ w.close }}</button>
        <button v-if="board" @click="emit('open', row.number)">
          #{{ row.number }} {{ row.title }}
        </button>
        <input v-else v-model="row.title" />
        <TaskFields :task="row" :tasks="allTasks ?? tasks" />
        <template v-if="!board">
          <h3>{{ w.depends }}</h3>
          <label v-for="r in tasks.filter((a) => a !== row)" :key="r.number">
            <input
              type="checkbox"
              :checked="
                links.some((l) => l.source === r.number && l.target === row?.number)
              "
              :disabled="!canBlock(links, r.number, row.number)"
              @change="dependency(r.number)"
            />
            {{ r.title }}
          </label>
          <button @click="emit('remove', row.number)">{{ w.remove }}</button>
        </template>
      </aside>
    </div>
  </div>
</template>
