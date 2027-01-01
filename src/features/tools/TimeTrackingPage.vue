<script setup lang="ts">
import { vTabMotion } from '@/ui/motion'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import TaskSelector from './TaskSelector.vue'
import { useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  trackPrefs,
  setTrackingPref,
  trackRevision,
  startActivity,
  controlActivity,
  restoreActivity,
} from './tracking'
import { listTasks, openTask, taskId, taskLabel, type TaskRow } from './taskCatalog'
import type { TaskRef } from './activityModel'
import { computed, ref, watch, onMounted } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { words as w } from '@/i18n'
import { run, report } from '@/ui/feedback'
import { compareRecord } from '@/api'
import { active } from '../profiles/session'

import { useRecords } from './records'
import { useKit } from './kit'
import { csv } from './devModel'
import { paused, recovered, running } from './personal'
import {
  duration,
  overlap,
  rangeFor,
  stamp,
  type Interval,
  type Project,
} from './activityModel'
import ToolPage from './ToolPage.vue'

const { download, confirmRemove } = useKit()
const { t } = useI18n()
const profile = active.value!
const route = useRoute()
const tasks = ref<TaskRow[]>([])
const task = ref<TaskRef>()
const filter = ref('')

watch(
  () => route.query.task,
  (key) => {
    if (typeof key === 'string') {
      const [uid, n] = key.split(':')

      task.value = { uid, number: Number(n) }
    }
  },
  { immediate: true },
)
onMounted(async () => {
  tasks.value = await listTasks()
})

function nameOf(ref: TaskRef) {
  const r = tasks.value.find((item) => taskId(item) === taskId(ref))

  return r ? taskLabel(r) : t('trackGone') + ' #' + ref.number
}

const newId = () => crypto.randomUUID()
const projects = useRecords<Project>('time_projects')
const entries = useRecords<Interval>('time_entries')

watch(trackRevision, () => entries.reload().catch(report))
const now = ref(Date.now())

useIntervalFn(() => {
  now.value = Date.now()
}, 1000)
const tabs = ['counter', 'history', 'stats'] as const
const tab = ref<(typeof tabs)[number]>('counter')
const selected = ref('')
const notes = ref('')
const available = computed(() => projects.rows.value.filter((p) => !p.archived))
const project = computed(
  () => available.value.find((p) => p.id === selected.value) ?? available.value[0],
)
const find = (id: string) => projects.rows.value.find((p) => p.id === id)
const edit = ref<Project>()
const original = ref<Interval>()
const draft = ref<{
  id: string
  parent: string
  start: string
  end: string
  notes: string
  task?: TaskRef
  session?: string
  paused?: boolean
}>()
const modes = ['day', 'week', 'month', 'range'] as const
const mode = ref<(typeof modes)[number]>('week')
const from = ref(stamp(Date.now()).slice(0, 10))
const to = ref(from.value)
const range = computed(() => rangeFor(mode.value, now.value, from.value, to.value))
const rows = computed(() =>
  entries.rows.value
    .map((item) => ({
      ...item,
      ms: overlap(item, range.value[0], range.value[1], now.value),
    }))
    .filter((i) => i.ms > 0 && (!filter.value || taskId(i.task) === filter.value))
    .sort((a, b) => b.start - a.start),
)
const byTask = computed(() => {
  const map = new Map<string, { task: TaskRef; ms: number }>()

  for (const row of rows.value) {
    if (row.task) {
      const id = taskId(row.task)

      map.set(id, { task: row.task, ms: row.ms + (map.get(id)?.ms ?? 0) })
    }
  }

  return [...map.values()]
})
const totals = computed(() =>
  projects.rows.value
    .map((p) => ({
      ...p,
      ms: rows.value.filter((i) => i.parent === p.id).reduce((a, b) => a + b.ms, 0),
    }))
    .filter((p) => p.ms)
    .sort((a, b) => b.ms - a.ms),
)
const sum = computed(() => totals.value.reduce((v, i) => v + i.ms, 0))

function saveProject(p: Project) {
  return run(async () => {
    await projects.save({ ...p, name: p.name.trim() })

    if (edit.value?.id === p.id) {
      selected.value = p.id
      edit.value = undefined
    }
  })
}

function start(previous?: Interval) {
  if (previous) {
    return run(() => controlActivity('resume'))
  }

  const p = project.value

  if (p) {
    return run(() => startActivity(p.id, notes.value, task.value))
  }
}

function save(item: Interval) {
  return run(async () => {
    await compareRecord(profile, 'time_entries', item.id, original.value, item)
    await restoreActivity()
    draft.value = undefined
  })
}

function stop(pause = false) {
  return run(() => controlActivity(pause ? 'pause' : 'stop'))
}

function change(item?: Interval) {
  original.value = entries.rows.value.find((row) => row.id === item?.id) ?? item
  draft.value = {
    id: item?.id ?? crypto.randomUUID(),
    parent: item?.parent ?? project.value?.id ?? '',
    notes: item?.notes ?? '',
    task: item?.task,
    session: item?.session,
    paused: item?.paused,
    start: stamp(item?.start ?? Date.now() - 3600000),
    end: item?.end === null ? '' : stamp(item?.end ?? Date.now()),
  }
}

function editedTime(value: string, previous?: number | null) {
  return previous != null && stamp(previous) === value ? previous : Date.parse(value)
}

const interval = computed(() => {
  const data = draft.value

  if (!data) {
    return null
  }

  const start = editedTime(data.start, original.value?.start)
  const end =
    !data.end && original.value?.end === null
      ? null
      : editedTime(data.end, original.value?.end)

  return { ...data, start, end }
})

function exportCsv() {
  return download(
    'time.csv',
    csv([
      [
        w.value.project,
        t('trackTask'),
        w.value.from,
        w.value.to,
        w.value.duration,
        w.value.note,
      ],
      ...rows.value.map((i) => [
        find(i.parent)?.name ?? '',
        i.task ? nameOf(i.task) : '',
        stamp(Math.max(i.start, range.value[0])),
        stamp(Math.min(i.end ?? now.value, range.value[1])),
        duration(i.ms),
        i.notes,
      ]),
    ]),
  )
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <label v-for="k in ['inside', 'desktop'] as const" :key="k">
        <input
          type="checkbox"
          :checked="trackPrefs[k]"
          @change="setTrackingPref(k).catch(report)"
        />
        {{ t(k === 'inside' ? 'trackInside' : 'trackDesktop') }}
      </label>
      <button :disabled="!projects.rows.value.length" @click="change()">
        {{ w.manual }}
      </button>
    </template>
    <div class="line">
      <button
        v-for="k in tabs"
        :key="k"
        :aria-pressed="tab === k"
        @click="
          () => {
            tab = k
            filter = ''
          }
        "
      >
        {{ w[k] }}
      </button>
    </div>
    <form v-if="draft && interval" class="panel" @submit.prevent="save(interval)">
      <TaskSelector v-model="draft.task" :tasks="tasks" />
      <div class="fields">
        <label>
          {{ w.project }}
          <AppSelect
            v-model="draft.parent"
            required
            :options="projects.rows.value.map((p) => ({ value: p.id, label: p.name }))"
          />
        </label>
        <label>
          {{ w.from }}
          <input v-model="draft.start" type="datetime-local" step="1" required />
        </label>
        <label>
          {{ w.to }}
          <input
            v-model="draft.end"
            type="datetime-local"
            step="1"
            :required="original?.end !== null"
          />
        </label>
        <label>
          {{ w.note }}
          <input v-model="draft.notes" />
        </label>
      </div>
      <div class="line">
        <button
          class="primary"
          :disabled="
            !Number.isFinite(interval.start) ||
            (interval.end !== null && !(interval.end > interval.start))
          "
        >
          {{ w.save }}
        </button>
        <button type="button" @click="draft = undefined">{{ w.cancel }}</button>
      </div>
    </form>
    <div v-if="tab === 'counter'" class="columns tab-pane">
      <section class="panel">
        <h2>{{ w.activity }}</h2>
        <template v-if="running">
          <strong>{{ find(running.parent)?.name }} · {{ running.notes }}</strong>
          <button
            v-if="running.task"
            :disabled="!tasks.some((r) => taskId(r) === taskId(running?.task))"
            @click="openTask(running.task)"
          >
            {{ nameOf(running.task) }}
          </button>
          <small>{{ stamp(running.start).replace('T', ' ') }}</small>
          <div class="digits">{{ duration(now - running.start) }}</div>
          <p v-if="recovered">{{ w.unfinished }}</p>
          <div class="line">
            <button v-if="recovered" @click="recovered = false">{{ w.resume }}</button>
            <button v-else @click="stop(true)">{{ w.pause }}</button>
            <button class="primary" @click="stop()">{{ w.stop }}</button>
            <button @click="change(running)">{{ w.change }}</button>
          </div>
        </template>
        <template v-else-if="paused">
          <strong>{{ find(paused.parent)?.name }} · {{ paused.notes }}</strong>
          <button
            v-if="paused.task"
            :disabled="!tasks.some((r) => taskId(r) === taskId(paused?.task))"
            @click="openTask(paused.task)"
          >
            {{ nameOf(paused.task) }}
          </button>
          <div class="digits">{{ duration(paused.end! - paused.start) }}</div>
          <div class="line">
            <button @click="start(paused)">{{ w.resume }}</button>
            <button @click="stop()">{{ w.stop }}</button>
            <button @click="change(paused)">{{ w.change }}</button>
          </div>
        </template>
        <template v-else>
          <TaskSelector v-model="task" :tasks="tasks" />
          <div class="digits">00:00:00</div>
          <AppSelect
            :model-value="project?.id"
            @change="selected = $event"
            :options="available.map((p) => ({ value: p.id, label: p.name }))"
          />
          <input v-model="notes" :placeholder="w.details" @keydown.enter="start()" />
          <button class="primary" :disabled="!project" @click="start()">
            {{ w.start }}
          </button>
        </template>
      </section>
      <section class="panel">
        <div class="line">
          <h2 class="grow">{{ w.projects }}</h2>
          <button
            @click="edit = { name: '', color: '#428777', id: newId(), archived: false }"
          >
            + {{ w.add }}
          </button>
        </div>
        <form v-if="edit" class="line" @submit.prevent="saveProject(edit)">
          <input v-model="edit.color" type="color" />
          <input v-model="edit.name" required class="grow" :placeholder="w.name" />
          <button class="primary" :disabled="!edit.name.trim()">{{ w.save }}</button>
          <button type="button" @click="edit = undefined">{{ w.cancel }}</button>
        </form>
        <p v-if="!projects.rows.value.length" class="hint">{{ w.empty }}</p>
        <div v-for="p in projects.rows.value" :key="p.id" class="line">
          <span
            :style="{
              background: p.color,
              width: '12px',
              height: '12px',
              borderRadius: '50%',
            }"
          />
          <strong class="grow" :class="{ 'opacity-50': p.archived }">{{ p.name }}</strong>
          <button @click="edit = { ...p }">{{ w.change }}</button>
          <button
            :disabled="running?.parent === p.id || paused?.parent === p.id"
            @click="saveProject({ ...p, archived: !p.archived })"
          >
            {{ p.archived ? w.restore : w.archive }}
          </button>
        </div>
      </section>
    </div>
    <template v-else>
      <div class="line">
        <AppSelect
          v-model="mode"
          :options="modes.map((value) => ({ value, label: w[value] }))"
        />
        <template v-if="mode === 'range'">
          <input v-model="from" type="date" />
          <input v-model="to" type="date" />
        </template>
        <button v-if="filter" @click="filter = ''">{{ t('trackTasks') }} ×</button>
        <strong class="grow">{{ w.total }} · {{ duration(sum) }}</strong>
        <button @click="exportCsv">CSV</button>
      </div>
      <section v-tab-motion="tab" class="panel tab-pane">
        <small v-if="!rows.length">{{ w.empty }}</small>
        <template v-if="tab === 'history'">
          <div v-for="e in rows" :key="e.id" class="line">
            <div class="grow">
              <strong>{{ find(e.parent)?.name }}</strong>
              {{ e.notes }}
              <button
                v-if="e.task"
                :disabled="!tasks.some((r) => taskId(r) === taskId(e.task))"
                @click="openTask(e.task)"
              >
                {{ nameOf(e.task) }}
              </button>
              <br />
              <small>
                {{ stamp(e.start).replace('T', ' ') }} —
                {{ e.end ? stamp(e.end).replace('T', ' ') : '…' }}
              </small>
            </div>
            <b>{{ duration(e.ms) }}</b>
            <button @click="change(e)">{{ w.change }}</button>
            <button
              v-if="e.end && !e.paused"
              @click="confirmRemove(() => entries.remove(e.id))"
            >
              {{ w.remove }}
            </button>
          </div>
        </template>
        <template v-else>
          <h2 v-if="byTask.length">{{ t('trackTasks') }}</h2>
          <button
            class="line"
            v-for="row in byTask"
            :key="taskId(row.task)"
            @click="
              () => {
                filter = taskId(row.task)
                tab = 'history'
              }
            "
          >
            <span class="grow">{{ nameOf(row.task) }}</span>
            {{ duration(row.ms) }}
          </button>
          <div v-for="p in totals" :key="p.id" class="stack">
            <div class="line">
              <strong class="grow">{{ p.name }}</strong>
              {{ duration(p.ms) }} · {{ Math.round((p.ms / sum) * 100) }}%
            </div>
            <div
              :style="{
                background: p.color,
                height: '13px',
                borderRadius: '6px',
                width: (p.ms / sum) * 100 + '%',
              }"
            />
          </div>
        </template>
      </section>
    </template>
  </ToolPage>
</template>

<style scoped>
.digits {
  font-size: clamp(28px, 5vw, 62px);
  font-weight: 550;
  letter-spacing: -0.04em;
  font-variant-numeric: tabular-nums;
  margin: 10px 0;
}
</style>
