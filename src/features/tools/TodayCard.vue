<script setup lang="ts">
import { quickNote } from '../system/system'
import { PenLine } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { Settings2, ArrowUp, ArrowDown, Files, ArrowUpRight } from '@lucide/vue'
import { words as w } from '@/i18n'
import { api, type CalendarEvent, titleOf, extension } from '@/api'
import { documentIcons } from '../workspace/documentIcons'
import { personalRoute, documentRoute } from '@/navigation'
import { run, report } from '@/ui/feedback'
import { active, user } from '../profiles/session'
import { folders } from '../workspace/folders'
import { todayPrefs as prefs, running, type Widget } from './personal'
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

async function load() {
  const profile = active.value!
  const key = ++loaded.value
  const start = new Date(date.value + 'T00:00')
  const end = new Date(start)

  end.setDate(end.getDate() + 7)
  const [summary, calendar] = await Promise.allSettled([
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
  ])

  if (key !== loaded.value || active.value !== profile) {
    return
  }

  data.value = summary.status === 'fulfilled' ? summary.value : undefined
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

watch(date, load, { immediate: true })
useIntervalFn(() => {
  now.value = Date.now()
  date.value = localDate()
}, 1000)
useIntervalFn(load, 60000)

function update(k?: Widget, step = 0) {
  const next = structuredClone({
    id: 'prefs',
    auto: prefs.value.auto,
    order: [...prefs.value.order],
    enabled: [...prefs.value.enabled],
  })

  if (!k) {
    next.auto = !next.auto
  } else if (step) {
    const i = next.order.indexOf(k)

    next.order.splice(i, 1)
    next.order.splice(i + step, 0, k)
  } else {
    next.enabled = next.enabled.includes(k)
      ? next.enabled.filter((a) => a !== k)
      : [...next.enabled, k]
  }

  const id = active.value!

  return run(async () => {
    await api(id, { op: 'saveRecord', kind: 'today_preferences', row: next })

    if (active.value === id) {
      prefs.value = next
    }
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
        ...(running.value
          ? [duration(now.value - running.value.start) + ' ' + running.value.notes]
          : []),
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
      <button :aria-label="w.settings" :aria-pressed="edit" @click="edit = !edit">
        <Settings2 :size="18" />
      </button>
    </header>
    <div v-if="edit" class="stack">
      <div v-for="(key, i) in prefs.order" :key="key" class="line">
        <label class="grow">
          <input
            type="checkbox"
            :checked="prefs.enabled.includes(key)"
            @change="update(key)"
          />
          {{ title(key) }}
        </label>
        <button :disabled="i === 0" :aria-label="w.up" @click="update(key, -1)">
          <ArrowUp :size="16" />
        </button>
        <button
          :disabled="i === prefs.order.length - 1"
          :aria-label="w.down"
          @click="update(key, 1)"
        >
          <ArrowDown :size="16" />
        </button>
      </div>
    </div>
    <div v-else class="grid-cards">
      <article v-if="cities.length" class="panel">
        <button class="bare title" @click="router.push(personalRoute('worldClock'))">
          <component
            :is="tools.find((tool) => tool.id === 'worldClock')!.icon"
            :size="19"
          />
          {{ t('kit.worldClock') }}
          <ArrowUpRight class="ml-auto" :size="16" />
        </button>
        <button
          v-for="city in cities"
          :key="city.name"
          class="bare row"
          @click="router.push(personalRoute('worldClock'))"
        >
          <span class="grow">{{ city.name }}</span>
          <small>{{ city.offset }}</small>
          <b>{{ city.time }}</b>
        </button>
      </article>
      <article
        v-for="key in prefs.order.filter((k) => prefs.enabled.includes(k))"
        :key="key"
        class="panel"
      >
        <button
          class="bare title"
          @click="key !== 'recent' && router.push(personalRoute(key))"
          :disabled="key === 'recent'"
        >
          <component :is="icon(key)" :size="19" />
          {{ title(key) }}
          <ArrowUpRight v-if="key !== 'recent'" class="ml-auto" :size="16" />
        </button>
        <template v-if="key === 'recent'">
          <button
            v-for="doc in recent"
            :key="doc.uid"
            class="bare row"
            @click="router.push(documentRoute(doc.folder, doc.name))"
          >
            <component
              :is="documentIcons[extension(doc.name)]"
              :size="15"
              class="shrink-0"
            />
            <span class="grow">{{ titleOf(doc.name) }}</span>
            <small>{{ doc.folder }}</small>
          </button>
          <small v-if="!recent.length">{{ w.empty }}</small>
        </template>
        <template v-else>
          <button
            v-for="(line, i) in lines(key)"
            :key="i"
            class="bare row"
            @click="
              key === 'calendar' && events?.[i]
                ? events[i].id.startsWith('birthday-')
                  ? router.push({
                      ...personalRoute('contacts'),
                      query: { contact: events[i].id.slice(9) },
                    })
                  : router.push({
                      ...personalRoute('calendar'),
                      query: { date: events[i].start.slice(0, 10), event: events[i].id },
                    })
                : router.push(personalRoute(key))
            "
          >
            {{ line }}
          </button>
          <small v-if="!lines(key).length">{{ w.empty }}</small>
        </template>
      </article>
    </div>
    <footer class="line">
      <label class="grow">
        <input type="checkbox" :checked="prefs.auto" @change="update()" />
        {{ w.auto }}
      </label>
    </footer>
  </div>
</template>

<style scoped>
.summary {
  padding: clamp(20px, 4vw, 36px);
  max-width: 1060px;
}
.summary h1 {
  font-size: clamp(20px, 3vw, 30px);
  letter-spacing: -0.03em;
  overflow-wrap: anywhere;
}
.summary .row {
  padding: 2px 0;
  min-height: 25px;
  border: 0;
}
.summary .panel:has(.row:nth-child(5)) {
  grid-row: span 2;
}
.summary .title:disabled {
  opacity: 1;
}
.grid-cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(290px, 100%), 1fr));
  gap: 14px;
}
.summary .panel {
  gap: 7px;
  min-height: 110px;
}
.title,
.row {
  display: flex;
  align-items: center;
  gap: 9px;
  text-align: left;
  overflow-wrap: anywhere;
}
.title {
  font-size: 15px;
  font-weight: 600;
  margin-bottom: 6px;
}
.title svg:first-child {
  color: #d48042;
}
.row {
  font-size: 14px;
  font-variant-numeric: tabular-nums;
  justify-content: space-between;
}
.row:hover,
.title:enabled:hover {
  text-decoration: underline;
}
</style>
