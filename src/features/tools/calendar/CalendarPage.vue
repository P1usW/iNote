<script setup lang="ts">
import { reminderRevision } from './reminders'
import { useRetained } from '@/ui/useRetained'
import { computed, ref, shallowRef, watch, onMounted } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { personalRoute } from '@/navigation'
import { birthdays, type Contact } from '../lifeModel'
import { useRecords } from '../records'
import { useI18n } from 'vue-i18n'
import { getLocalTimeZone, parseDate, today } from '@internationalized/date'
import { useIntervalFn } from '@vueuse/core'
import { ChevronLeft, ChevronRight, Plus } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { api, type CalendarEvent, type EventInput } from '@/api'
import { active } from '@/features/profiles/session'
import { dismissFeedback, report } from '@/ui/feedback'
import {
  type CalendarDay,
  type CalendarView,
  eventsByDay,
  newEvent,
  period,
} from './calendarModel'
import CalendarMonth from './CalendarMonth.vue'
import CalendarWeek from './CalendarWeek.vue'
import EventDialog from './EventDialog.vue'
import { notificationsOff, notificationPermission } from './reminders'
import { stamp } from '../activityModel'

const { t, locale } = useI18n()
const router = useRouter()
const { rows: contacts } = useRecords<Contact>('contacts')
const localToday = () => today(getLocalTimeZone())
const todayDate = ref(localToday().toString())
const anchor = shallowRef(localToday())
const route = useRoute()
const target = ref('')

onMounted(() => notificationPermission())

watch(
  () => [route.query.date, route.query.event, route.query.reminder],
  ([date, id]) => {
    if (typeof date === 'string' && typeof id === 'string') {
      try {
        anchor.value = parseDate(date)
        target.value = id
      } catch {
        target.value = ''
      }
    }
  },
  { immediate: true },
)
const view = ref<CalendarView>('month')
const range = computed(() => period(anchor.value, view.value))
const events = shallowRef<CalendarEvent[]>([])
const draft = shallowRef<(EventInput & { id?: string }) | null>(null)
const { shown: displayEvent, release } = useRetained(draft)

watch(
  () => route.query.createAt,
  (at) => {
    if (
      typeof at === 'string' &&
      /^\d{4}-\d\d-\d\dT\d\d:\d\d$/.test(at) &&
      Number.isFinite(Date.parse(at))
    ) {
      const date = at.slice(0, 10)

      anchor.value = parseDate(date)
      draft.value = {
        ...newEvent(date),
        start: at,
        end: stamp(Date.parse(at) + 3600000).slice(0, 16),
      }
    }
  },
  { immediate: true },
)

const revision = ref(0)
const exceptions = ref<CalendarEvent[]>()

async function showExceptions() {
  if (!active.value) {
    return
  }

  exceptions.value = await api(active.value, { op: 'calendarExceptions' })
}

async function restore(id: string) {
  if (!active.value) {
    return
  }

  await api(active.value, { op: 'changeOccurrence', id, scope: 'restore' })
  reminderRevision.value++
  refresh()
  await showExceptions()
}

const failed = ref(false)
const loading = ref(false)
const heading = computed(() => {
  const options = { timeZone: 'UTC', year: 'numeric' } as const

  if (view.value === 'month') {
    return new Intl.DateTimeFormat(locale.value, { ...options, month: 'long' }).format(
      anchor.value.toDate('UTC'),
    )
  }

  const dates = range.value.dates

  return new Intl.DateTimeFormat(locale.value, {
    ...options,
    month: 'short',
    day: 'numeric',
  }).formatRange(dates[0].toDate('UTC'), dates[dates.length - 1].toDate('UTC'))
})
const days = computed<CalendarDay[]>(() => {
  const { dates } = range.value
  const byDay = eventsByDay(dates, [
    ...events.value,
    ...birthdays(contacts.value, dates, t('kit.birthday')),
  ])
  const weekday = new Intl.DateTimeFormat(locale.value, {
    weekday: 'short',
    timeZone: 'UTC',
  })
  const label = new Intl.DateTimeFormat(locale.value, {
    dateStyle: 'full',
    timeZone: 'UTC',
  })

  return dates.map((date, index) => {
    const value = date.toDate('UTC')

    return {
      date: date.toString(),
      weekday: weekday.format(value),
      label: label.format(value),
      number: date.day,
      isToday: date.toString() === todayDate.value,
      inMonth: date.month === anchor.value.month,
      events: byDay[index],
    }
  })
})

useIntervalFn(() => {
  todayDate.value = localToday().toString()
}, 60_000)

watch(
  [range, active, revision],
  async ([{ start, end }, profile], _, onCleanup) => {
    let stale = false

    onCleanup(() => {
      stale = true
    })
    events.value = []
    failed.value = false

    if (!profile) {
      return
    }

    loading.value = true

    try {
      const result = await api(profile, { op: 'listCalendarEvents', start, end })

      if (!stale) {
        events.value = result

        if (target.value) {
          const found = result.find((e) => e.id === target.value)

          if (found) {
            draft.value = found
          }

          target.value = ''
        }
      }
    } catch (error) {
      if (!stale) {
        failed.value = true
        report(error)
      }
    } finally {
      if (!stale) {
        loading.value = false
      }
    }
  },
  { immediate: true },
)

function move(step: number) {
  anchor.value = anchor.value.add(
    view.value === 'month' ? { months: step } : { weeks: step },
  )
}

function create(date: string, hour?: number, allDay?: boolean) {
  dismissFeedback()
  draft.value = newEvent(date, hour, allDay)
}

function edit(event: CalendarEvent) {
  if (event.id.startsWith('birthday-')) {
    return router.push({
      ...personalRoute('contacts'),
      query: { contact: event.id.slice(9) },
    })
  }

  dismissFeedback()
  draft.value = event
}

function refresh(start?: string) {
  dismissFeedback()
  draft.value = null

  if (start && start.slice(0, 10) !== anchor.value.toString()) {
    anchor.value = parseDate(start.slice(0, 10))
  } else {
    revision.value++
  }
}
</script>

<template>
  <section class="calendar-page" :aria-busy="loading">
    <header>
      <h1>{{ t('calendar.title') }}</h1>
      <Button data-sound="dialog" @click="create(anchor.toString())">
        <Plus />
        {{ t('calendar.event') }}
      </Button>
      <Button
        variant="outline"
        @click="exceptions ? (exceptions = undefined) : showExceptions().catch(report)"
      >
        {{ t('recExceptions') }}
      </Button>
    </header>
    <div
      v-if="exceptions"
      class="mx-5 max-h-40 overflow-auto rounded-lg border p-3 text-sm"
    >
      <span v-if="!exceptions.length">—</span>
      <div
        v-for="e in exceptions"
        :key="e.id"
        class="flex items-center justify-between gap-3"
      >
        <span>
          {{ e.original }} · {{ e.title }} →
          {{ e.cancelled ? '×' : e.start.replace('T', ' ') }}
        </span>
        <Button size="sm" variant="ghost" @click="restore(e.id).catch(report)">
          {{ t('recRestore') }}
        </Button>
      </div>
    </div>
    <button
      v-if="notificationsOff"
      class="mx-5 text-left text-sm text-muted-foreground"
      @click="notificationPermission(true)"
    >
      {{ t('kit.noNotifications') }}
    </button>
    <div class="calendar-toolbar">
      <div class="period">
        <Button
          size="icon-sm"
          variant="ghost"
          :aria-label="t('calendar.previous')"
          @click="move(-1)"
        >
          <ChevronLeft />
        </Button>
        <h2 aria-live="polite">{{ heading }}</h2>
        <Button
          size="icon-sm"
          variant="ghost"
          :aria-label="t('calendar.next')"
          @click="move(1)"
        >
          <ChevronRight />
        </Button>
      </div>
      <Button size="sm" variant="outline" @click="anchor = localToday()">
        {{ t('calendar.today') }}
      </Button>
      <div class="view-picker">
        <button
          v-for="mode in ['month', 'week'] as const"
          :key="mode"
          :aria-pressed="view === mode"
          data-sound="tab"
          @click="view = mode"
        >
          {{ t('calendar.' + mode) }}
        </button>
      </div>
    </div>
    <div v-if="failed" class="m-auto">
      <Button variant="outline" @click="refresh()">
        {{ t('retry') }}
      </Button>
    </div>
    <CalendarMonth
      v-else-if="view === 'month'"
      :days="days"
      @create="create"
      @edit="edit"
    />
    <CalendarWeek v-else :days="days" @create="create" @edit="edit" />
    <EventDialog
      v-if="displayEvent && active"
      :key="displayEvent.id"
      :open="!!draft"
      @closed="release"
      :event="displayEvent"
      :profile="active"
      @close="draft = null"
      @saved="refresh"
    />
  </section>
</template>

<style scoped>
.calendar-page {
  --calendar-inset: clamp(14px, 2.4vw, 36px);
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  padding-top: var(--calendar-inset);
  gap: 18px;
}
.calendar-page header,
.calendar-toolbar {
  margin-inline: var(--calendar-inset);
}
.calendar-page :deep(.calendar-scroll) {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 var(--calendar-inset) var(--calendar-inset);
}
.calendar-page header,
.calendar-toolbar,
.period,
.view-picker {
  display: flex;
  align-items: center;
}
.calendar-page header {
  justify-content: space-between;
}
.calendar-page h1 {
  font-size: clamp(26px, 2.7vw, 38px);
}
.calendar-toolbar {
  gap: 12px;
  flex-wrap: wrap;
}
.period {
  gap: 6px;
  margin-left: -6px;
}
.period h2 {
  text-align: center;
  font-variant-numeric: tabular-nums;
  min-width: 9em;
}
.period h2::first-letter {
  text-transform: uppercase;
}
.view-picker {
  margin-left: auto;
  padding: 3px;
  background: var(--muted);
  border-radius: 9px;
}
.view-picker button {
  border-radius: 6px;
  padding: 4px 12px;
  color: var(--muted-foreground);
  font-weight: 500;
  font-size: 13px;
}
.view-picker [aria-pressed='true'] {
  background: var(--background);
  color: var(--foreground);
  box-shadow: 0 1px 3px #0001;
}
@media (max-width: 900px) {
  .calendar-page {
    gap: 10px;
  }
  .period h2 {
    font-size: 14px;
    min-width: 0;
  }
  .view-picker button {
    padding: 3px 8px;
  }
  .calendar-toolbar {
    gap: 6px;
  }
}
</style>
