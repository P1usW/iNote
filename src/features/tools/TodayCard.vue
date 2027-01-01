<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { useElementSize } from '@vueuse/core'
import { arrange, makeBlocks, type Block } from './dashboard'
import { listTasks, openTask, taskId, type TaskRow } from './taskCatalog'
import {
  trackRevision,
  currentActivity,
  startActivity,
  activityName,
  activeTask,
} from './tracking'
import { toggle } from './clocks'
import { catalog, flushAll, syncDesks, focusTab } from '../workspace/tabs'
import { readDraft, writeDraft } from '@/api'
import { useBoard } from '../editors/board/boardModel'
import { newEvent } from './calendar/calendarModel'
import EventDialog from './calendar/EventDialog.vue'
import { quickNote } from '../system/system'
import { PenLine } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { Settings2, Grip, MoveDiagonal2, Files, ArrowUpRight } from '@lucide/vue'
import { words as w } from '@/i18n'
import { api, type CalendarEvent, titleOf, extension } from '@/api'
import { documentIcons } from '../workspace/documentIcons'
import { personalRoute, documentRoute } from '@/navigation'
import { run, report } from '@/ui/feedback'
import { active, user } from '../profiles/session'
import { folders } from '../workspace/folders'
import { todayPrefs as prefs, type Widget } from './personal'
import { tools } from './registry'
import { clocks, remaining, total } from './clocks'
import { birthdays, localDate } from './lifeModel'
import { parseDate } from '@internationalized/date'
import { useRecords } from './records'
import { cityName, localInfo, validZone, type WorldPrefs } from './worldModel'
import { duration, stamp, type Summary, type Project } from './activityModel'
import './tools.css'

const { locale, t } = useI18n()
const router = useRouter()
const edit = ref(false)
const date = ref(localDate())
const now = ref(Date.now())
const data = ref<Summary>()
const events = ref<CalendarEvent[]>()
const projects = useRecords<Project>('time_projects')
const projectOptions = computed(() =>
  projects.rows.value
    .filter((p) => !p.archived)
    .map((p) => ({ value: p.id, label: p.name })),
)
const world = useRecords<WorldPrefs>('world_clocks')
const cities = computed(() => {
  const saved = world.rows.value[0]

  if (!saved || !validZone(saved.base)) {
    return []
  }

  return saved.cities
    .filter((c) => c.today && validZone(c.zone))
    .map((c) => ({
      ...localInfo(c.zone, saved.base, now.value),
      name: cityName(c.zone, locale.value),
    }))
})
const title = (key: Widget) =>
  key === 'recent' ? w.value.recent : t(tools.find((tool) => tool.id === key)!.label)
const icon = (key: Widget) => tools.find((tool) => tool.id === key)?.icon ?? Files
const hour = computed(() => new Date(now.value).getHours())
const recent = computed(() =>
  folders.value
    .flatMap((f) =>
      f.documents.filter((d) => d.openedAt).map((d) => ({ ...d, folder: f.path })),
    )
    .sort((a, b) => b.openedAt! - a.openedAt!)
    .slice(0, 5),
)
const cost = (n: number) =>
  new Intl.NumberFormat(locale.value, {
    style: 'currency',
    currency: data.value?.currency || 'RUB',
  }).format(n / 100)
const loaded = ref(0)
const tasks = ref<TaskRow[]>([])
const days = computed(() =>
  Array.from({ length: 7 }, (_, i) => parseDate(date.value).add({ days: i })),
)
const calendarDays = ref<CalendarEvent[]>([])

async function load() {
  const profile = active.value!
  const key = ++loaded.value
  const start = new Date(date.value + 'T00:00')
  const end = new Date(start)

  end.setDate(end.getDate() + 7)
  const [summary, calendar, taskList] = await Promise.allSettled([
    api(profile, {
      op: 'todaySummary',
      date: date.value,
      start: +start,
      end: Math.max(+start + 1, Date.now()),
    }),
    api(profile, {
      op: 'listCalendarEvents',
      start: date.value + 'T00:00',
      end: stamp(+end).slice(0, 16),
    }),
    listTasks(true),
  ])

  if (key !== loaded.value || active.value !== profile) {
    return
  }

  data.value = summary.status === 'fulfilled' ? summary.value : undefined
  tasks.value = taskList.status === 'fulfilled' ? taskList.value : []
  calendarDays.value = [
    ...(calendar.status === 'fulfilled' ? calendar.value : []),
    ...birthdays(data.value?.contacts ?? [], days.value, t('kit.birthday')),
  ]
  const currentMinute = stamp(Date.now()).slice(0, 16)

  events.value =
    calendar.status === 'fulfilled'
      ? [
          ...birthdays(
            data.value?.contacts ?? [],
            [parseDate(date.value)],
            t('kit.birthday'),
          ),
          ...calendar.value
            .filter((e) => e.end > currentMinute)
            .sort((a, b) => a.start.localeCompare(b.start)),
        ]
      : undefined
}

watch([date, trackRevision], load, { immediate: true })
useIntervalFn(() => {
  now.value = Date.now()
  date.value = localDate()
}, 1000)
useIntervalFn(load, 60000)

const boards = computed(() =>
  [...catalog.value.values()].filter((f) => f.name.endsWith('.todo.json')),
)
const boardOptions = computed(() =>
  boards.value.map((f) => ({ value: f.uid, label: f.folder + ' / ' + titleOf(f.name) })),
)
const blocks = computed(() =>
  makeBlocks(
    prefs.value,
    boards.value.map((f) => f.uid),
    cities.value.length > 0,
  ),
)
const draft = ref<Block[]>([])
const allBoards = ref(false)
const auto = ref(false)
const profile = active.value!
const event = ref<ReturnType<typeof newEvent>>()
const action = ref('')
const board = ref('')
const taskTitle = ref('')
const due = ref('')
const project = ref('')
const grid = ref<HTMLElement>()
const { width } = useElementSize(grid)
const columns = computed(() => (width.value < 570 ? 4 : width.value < 900 ? 8 : 12))
const drag = ref<{ original: Block; resize: boolean; x: number; y: number }>()
const preview = ref<Block>()
const shown = computed(() =>
  arrange(
    (edit.value ? draft.value : blocks.value).filter((b) => b.visible),
    columns.value,
  ),
)
const uid = (b: Block) => b.id.slice(6)
const boardFile = (b: Block) => catalog.value.get(uid(b))

function heading(b: Block) {
  if (b.id === 'week') {
    return t('todayWeek')
  }

  if (b.id === 'worldClock') {
    return t('kit.worldClock')
  }

  if (b.id.startsWith('board:')) {
    const file = boardFile(b)

    return b.name || (file ? titleOf(file.name) : t('todayUnknown'))
  }

  return title(b.id as Widget)
}

function boardTasks(b: Block) {
  const today = date.value
  const weekEnd = days.value[0]
    .add({ days: 6 - ((new Date(today + 'T12:00').getDay() + 6) % 7) })
    .toString()

  return tasks.value
    .filter(
      (r) =>
        r.uid === uid(b) &&
        (!b.hideDone || !r.done) &&
        (b.filter === 'all' ||
          (r.due &&
            (b.filter === 'week'
              ? r.due >= today && r.due <= weekEnd
              : r.due <= (b.filter === 'late' ? today : days.value[6].toString())))),
    )
    .sort((a, b) => (a.due || 'z').localeCompare(b.due || 'z'))
}

const week = computed(() =>
  days.value.map((d) => {
    const day = d.toString()
    const events = calendarDays.value.filter(
      (e) => e.start < d.add({ days: 1 }).toString() + 'T00:00' && e.end > day + 'T00:00',
    )
    const list = tasks.value.filter(
      (r) => !r.done && (r.due === day || (r.milestone && !r.due && r.start === day)),
    )

    return { day, events, list, count: events.length + list.length }
  }),
)

function openEvent(e: CalendarEvent) {
  return e.id.startsWith('birthday-')
    ? router.push({ ...personalRoute('contacts'), query: { contact: e.id.slice(9) } })
    : router.push({
        ...personalRoute('calendar'),
        query: { date: e.start.slice(0, 10), event: e.id },
      })
}

function configure() {
  draft.value = structuredClone(blocks.value)
  auto.value = prefs.value.auto
  allBoards.value = prefs.value.allBoards ?? false
  action.value = ''
  edit.value = true
}

function showBoards() {
  for (const b of draft.value.filter((b) => b.id.startsWith('board:'))) {
    b.visible = allBoards.value
  }

  draft.value = arrange(draft.value)
}

function save() {
  const next = {
    ...prefs.value,
    auto: auto.value,
    allBoards: allBoards.value,
    blocks: arrange(draft.value),
    enabled: prefs.value.order.filter(
      (k) => draft.value.find((b) => b.id === k)?.visible,
    ),
  }

  return run(async () => {
    await api(profile, { op: 'saveRecord', kind: 'today_preferences', row: next })
    prefs.value = next
    edit.value = false
  })
}

const position = (b: Block) => ({
  gridColumn: b.x + 1 + ' / span ' + b.width,
  gridRow: b.y + 1 + ' / span ' + b.height,
})

function touched(b: Block, resize: boolean, x: number, y: number) {
  const result = { ...b }

  if (resize) {
    result.width = Math.min(columns.value - b.x, Math.max(1, b.width + x))
    result.height = Math.min(24, Math.max(2, b.height + y))
  } else {
    result.x = Math.min(columns.value - b.width, Math.max(0, b.x + x))
    result.y = Math.max(0, b.y + y)
  }

  return result
}

function commit(b: Block) {
  draft.value = arrange(
    draft.value.map((old) => (old.id === b.id ? b : old)),
    12,
    b.id,
  )
}

function key(e: KeyboardEvent, b: Block, resize: boolean) {
  if (!e.key.startsWith('Arrow')) {
    return
  }

  e.preventDefault()
  commit(
    touched(
      b,
      resize,
      Number(e.key === 'ArrowRight') - Number(e.key === 'ArrowLeft'),
      Number(e.key === 'ArrowDown') - Number(e.key === 'ArrowUp'),
    ),
  )
}

function begin(e: PointerEvent, b: Block, resize: boolean) {
  const el = e.currentTarget as HTMLElement

  el.setPointerCapture(e.pointerId)
  drag.value = { original: b, resize, x: e.clientX, y: e.clientY }
  preview.value = b
}

function move(e: PointerEvent) {
  const d = drag.value

  if (!d) {
    return
  }

  preview.value = touched(
    d.original,
    d.resize,
    Math.round((e.clientX - d.x) / ((width.value + 12) / columns.value)),
    Math.round((e.clientY - d.y) / 84),
  )
}

function finish() {
  if (preview.value) {
    commit(preview.value)
  }

  preview.value = undefined
  drag.value = undefined
}

function createTask() {
  const file = catalog.value.get(board.value)

  if (!file || !taskTitle.value.trim()) {
    return
  }

  return run(async () => {
    await flushAll()
    const doc = await readDraft(profile, file.folder, file.name)

    if (doc.uid !== file.uid) {
      throw 'externalConflict'
    }

    const model = useBoard(doc.content, user.value!.login)

    model.addCard(null, {
      title: taskTitle.value.trim(),
      description: '',
      kind: 'task',
      priority: 'normal',
    })

    if (due.value) {
      model.board.backlog.at(-1)!.due = due.value
    }

    await writeDraft(
      profile,
      file.folder,
      file.name,
      JSON.stringify(model.board),
      doc.version,
    )
    action.value = ''
    taskTitle.value = ''
    due.value = ''
    await syncDesks()
    await load()
  })
}

function lines(key: Widget): string[] {
  const d = data.value

  if (key === 'calendar') {
    return (
      events.value
        ?.slice(0, 5)
        .map(
          (e) =>
            (e.start.slice(0, 10) > date.value ? e.start.slice(5, 10) + '  ' : '') +
            (e.allDay ? '' : e.start.slice(11) + '  ') +
            e.title,
        ) ?? [w.value.failed]
    )
  }

  if (key === 'timer') {
    return [
      clocks.countdown.started !== null ? duration(remaining.value) : '',
      clocks.watch.started !== null ? duration(total.value) : '',
    ].filter(Boolean)
  }

  if (!d) {
    return [w.value.failed]
  }

  switch (key) {
    case 'diary':
      return [d.diary ? w.value.saved : w.value.write]
    case 'timeTracking':
      return [
        ...d.times.map(
          (a) =>
            (projects.rows.value.find((p) => p.id === a.id)?.name ?? '') +
            ' · ' +
            duration(a.ms),
        ),
      ]
    case 'finance':
      return [
        t('kit.income') + '  ' + cost(d.income),
        t('kit.expense') + '  ' + cost(d.expense),
      ]
    case 'typing':
      return [
        w.value.last + '  ' + d.latest + ' ' + w.value.speed,
        w.value.record + '  ' + d.best + ' ' + w.value.speed,
      ]
    case 'library':
      return d.library
    case 'cards':
      return d.decks.map((x) => x.name)
    default:
      return []
  }
}
</script>

<template>
  <div class="kit summary">
    <header class="line">
      <div class="grow">
        <h1>
          {{ hour < 12 ? w.morning : hour < 18 ? w.afternoon : w.evening }},
          {{ user?.login }}!
        </h1>
        <p class="hint">
          {{ new Date(now).toLocaleDateString(locale, { dateStyle: 'full' }) }}
        </p>
      </div>
      <button class="line" @click="quickNote().catch(report)">
        <PenLine :size="16" />
        {{ $t('system.quick') }}
      </button>
      <button
        :aria-label="t('todayCatalog')"
        :aria-pressed="edit"
        @click="edit ? (edit = false) : configure()"
      >
        <Settings2 :size="18" />
      </button>
    </header>

    <div class="line" v-if="!edit">
      <button @click="event = newEvent(date)">+ {{ t('todayEvent') }}</button>
      <button
        v-if="boards.length"
        @click="
          () => {
            action = action === 'card' ? '' : 'card'
            board = boards[0].uid
          }
        "
      >
        + {{ t('todayNew') }}
      </button>
      <button :disabled="clocks.countdown.started !== null" @click="toggle('countdown')">
        {{ t('todayTimer') }}
      </button>
      <button
        @click="action = action === 'track' ? '' : 'track'"
        :disabled="!!currentActivity"
      >
        {{ t('trackStart') }}
      </button>
    </div>
    <EventDialog
      v-if="event"
      :profile="profile"
      :open="true"
      :event="event"
      @close="event = undefined"
      @saved="
        () => {
          event = undefined
          load()
        }
      "
    />
    <form v-if="action === 'card'" class="line" @submit.prevent="createTask">
      <AppSelect v-model="board" :options="boardOptions" />
      <input required v-model="taskTitle" :placeholder="t('todayNew')" />
      <input type="date" v-model="due" />
      <button class="primary">{{ w.save }}</button>
    </form>
    <div v-if="action === 'track'" class="line">
      <AppSelect
        v-if="projectOptions.length"
        v-model="project"
        :options="projectOptions"
      />
      <button
        v-if="projectOptions.length"
        :disabled="!project"
        @click="
          run(async () => {
            await startActivity(project, '')
            action = ''
          })
        "
      >
        {{ w.start }}
      </button>
      <button v-else @click="router.push(personalRoute('timeTracking'))">
        {{ w.projects }}
      </button>
    </div>
    <section v-if="edit" class="panel">
      <div class="line">
        <h2 class="grow">{{ t('todayBlocks') }}</h2>
        <label>
          <input type="checkbox" v-model="auto" />
          {{ w.auto }}
        </label>
        <label>
          <input type="checkbox" v-model="allBoards" @change="showBoards" />
          {{ t('todayBoards') }}
        </label>
        <button @click="edit = false">{{ w.cancel }}</button>
        <button class="primary" @click="save">{{ w.save }}</button>
      </div>
      <div class="line max-h-52 overflow-auto">
        <label v-for="b in draft" :key="b.id" class="rounded-lg border px-3 py-2 text-sm">
          <input
            type="checkbox"
            v-model="b.visible"
            @change="
              b.id.startsWith('board:') && !b.visible ? (allBoards = false) : undefined
            "
          />
          {{ heading(b) }}
          <small v-if="boardFile(b)">{{ boardFile(b)?.folder }}</small>
        </label>
      </div>
    </section>
    <div
      ref="grid"
      class="dashboard"
      :style="{ gridTemplateColumns: 'repeat(' + columns + ',minmax(0,1fr))' }"
      @pointermove="move"
      @pointerup="finish"
      @pointercancel="
        () => {
          drag = undefined
          preview = undefined
        }
      "
    >
      <article
        v-for="b in shown"
        :key="b.id"
        class="panel relative min-w-0 overflow-auto"
        :style="position(b)"
      >
        <div class="line">
          <button
            v-if="edit"
            class="handle"
            :aria-label="t('todayMove')"
            :title="t('todayMove')"
            @pointerdown="begin($event, b, false)"
            @keydown="key($event, b, false)"
          >
            <Grip :size="16" />
          </button>
          <button
            class="bare title grow min-w-0"
            :disabled="edit || b.id === 'recent'"
            @click="
              b.id.startsWith('board:')
                ? focusTab(uid(b))
                : router.push(
                    personalRoute(
                      b.id === 'week'
                        ? 'calendar'
                        : (b.id as Exclude<Widget, 'recent'> | 'worldClock'),
                    ),
                  )
            "
          >
            <component :is="icon(b.id as Widget)" :size="17" />
            <span class="truncate">{{ heading(b) }}</span>
            <ArrowUpRight v-if="!edit" class="ml-auto shrink-0" :size="14" />
          </button>
          <button
            v-if="edit"
            class="handle"
            :title="t('todayResize')"
            :aria-label="t('todayResize')"
            @pointerdown="begin($event, b, true)"
            @keydown="key($event, b, true)"
          >
            <MoveDiagonal2 :size="16" />
          </button>
        </div>
        <template v-if="b.id.startsWith('board:')">
          <small>{{ boardFile(b)?.folder }}</small>
          <template v-if="edit">
            <input
              :value="b.name"
              :placeholder="heading(b)"
              @input="commit({ ...b, name: ($event.target as HTMLInputElement).value })"
            />
            <AppSelect
              :model-value="b.filter"
              @change="commit({ ...b, filter: $event })"
              :options="[
                { value: 'soon', label: t('todaySoon') },
                { value: 'late', label: t('todayLate') },
                { value: 'week', label: t('todayDue') },
                { value: 'all', label: t('todayAll') },
              ]"
            />
            <label>
              <input
                type="checkbox"
                :checked="b.hideDone"
                @change="commit({ ...b, hideDone: !b.hideDone })"
              />
              {{ t('todayDone') }}
            </label>
          </template>
          <template v-else>
            <button
              class="bare row"
              v-for="r in boardTasks(b)"
              :key="r.number"
              @click="openTask(r)"
            >
              <span :class="{ 'line-through': r.done }">
                #{{ r.number }} {{ r.title }}
              </span>
              <small :class="{ 'text-destructive': r.due && r.due < date && !r.done }">
                {{ r.due }}
              </small>
            </button>
            <small v-if="!boardTasks(b).length">{{ w.empty }}</small>
          </template>
        </template>
        <div class="week" v-else-if="b.id === 'week'">
          <div v-for="d in week" :key="d.day" class="flex flex-col gap-1">
            <button
              class="line justify-between"
              :title="t('todayWeekHint')"
              @click="router.push({ ...personalRoute('diary'), query: { date: d.day } })"
            >
              {{ d.day.slice(5) }}
              <b>{{ d.count }}</b>
            </button>
            <button
              class="bare row"
              v-for="e in d.events"
              :key="e.id"
              @click="openEvent(e)"
            >
              {{ e.title }}
            </button>
            <button
              class="bare row"
              v-for="task in d.list"
              :key="taskId(task)"
              @click="openTask(task)"
            >
              {{ task.milestone ? '◆' : '#' + task.number }} {{ task.title }}
            </button>
          </div>
        </div>
        <template v-else-if="b.id === 'worldClock'">
          <button
            v-for="city in cities"
            :key="city.name"
            class="bare row"
            @click="router.push(personalRoute('worldClock'))"
          >
            <span>{{ city.name }}</span>
            <small>{{ city.offset }}</small>
            <b>{{ city.time }}</b>
          </button>
          <small v-if="!cities.length">{{ w.empty }}</small>
        </template>
        <template v-else-if="b.id === 'recent'">
          <button
            v-for="doc in recent"
            :key="doc.uid"
            class="bare row"
            @click="router.push(documentRoute(doc.folder, doc.name))"
          >
            <component :is="documentIcons[extension(doc.name)]" :size="15" />
            <span class="grow">{{ titleOf(doc.name) }}</span>
            <small>{{ doc.folder }}</small>
          </button>
          <small v-if="!recent.length">{{ w.empty }}</small>
        </template>
        <template v-else>
          <div class="line" v-if="b.id === 'timeTracking' && currentActivity">
            <button class="bare row" @click="router.push(personalRoute('timeTracking'))">
              {{ activityName }}
              <b>{{ duration((currentActivity.end ?? now) - currentActivity.start) }}</b>
              <small v-if="currentActivity.paused">{{ w.paused }}</small>
            </button>
            <button v-if="activeTask" class="bare row" @click="openTask(activeTask)">
              #{{ activeTask.number }} {{ activeTask.title }}
            </button>
            <small v-else-if="currentActivity.task">{{ t('trackGone') }}</small>
          </div>
          <button
            v-for="(line, i) in lines(b.id as Widget)"
            :key="i"
            class="bare row"
            @click="
              b.id === 'calendar' && events?.[i]
                ? openEvent(events[i])
                : router.push(personalRoute(b.id as Exclude<Widget, 'recent'>))
            "
          >
            {{ line }}
          </button>
          <small
            v-if="
              !lines(b.id as Widget).length &&
              !(b.id === 'timeTracking' && currentActivity)
            "
          >
            {{ w.empty }}
          </small>
        </template>
      </article>
      <div
        v-if="preview"
        class="pointer-events-none z-10 rounded-xl border-2 border-dashed border-primary bg-primary/10"
        :style="position(preview)"
      />
    </div>
  </div>
</template>

<style scoped>
.dashboard {
  display: grid;
  grid-auto-rows: 72px;
  gap: 12px;
}
.dashboard .panel {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-height: 0;
}
.week {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(126px, 100%), 1fr));
  gap: 10px;
}
.handle {
  cursor: grab;
  touch-action: none;
}
.summary {
  padding: clamp(16px, 3vw, 34px);
  display: grid;
  gap: 14px;
}
.summary h1 {
  font-size: clamp(20px, 3vw, 30px);
  letter-spacing: -0.03em;
}
.row,
.title {
  display: flex;
  align-items: center;
  text-align: left;
  justify-content: space-between;
  gap: 8px;
  overflow-wrap: anywhere;
}
.summary .row {
  padding: 2px 0;
  min-height: 25px;
  border: 0;
  font-size: 14px;
}
.title {
  font-size: 15px;
  font-weight: 600;
}
.title:disabled {
  opacity: 1;
}
.title svg:first-child {
  color: #d48042;
}
.row:hover,
.title:enabled:hover {
  text-decoration: underline;
}
</style>
