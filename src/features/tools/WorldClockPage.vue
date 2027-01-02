<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { useRouter } from 'vue-router'
import { ChevronUp, ChevronDown, Star, X } from '@lucide/vue'
import { getLocalTimeZone } from '@internationalized/date'
import { personalRoute } from '@/navigation'
import { run } from '@/ui/feedback'
import { useKit } from './kit'
import { useRecords } from './records'
import { stamp } from './activityModel'
import {
  city,
  cityName,
  hhmm,
  localInfo,
  schedule,
  validZone,
  type City,
  type WorldPrefs,
} from './worldModel'
import ToolPage from './ToolPage.vue'

const { l, locale } = useKit()
const router = useRouter()
const { rows, ready, save } = useRecords<WorldPrefs>('world_clocks')
const local = getLocalTimeZone()
const zones = [...new Set([local, 'UTC', ...Intl.supportedValuesOf('timeZone')])]
const query = ref('')
const now = ref(Date.now())

useIntervalFn(() => {
  now.value = Date.now()
}, 1000)
const cities = computed(
  () => rows.value[0]?.cities.filter((c) => validZone(c.zone)) ?? [city(local)],
)
const base = computed(
  () =>
    cities.value.find((c) => c.zone === rows.value[0]?.base)?.zone ??
    cities.value[0]?.zone ??
    local,
)
const choices = computed(() => {
  const text = query.value.toLowerCase().trim().replaceAll(' ', '_')
  const used = new Set(cities.value.map((c) => c.zone))

  return zones
    .filter(
      (zone) =>
        !used.has(zone) &&
        (text
          ? (zone + ' ' + cityName(zone, 'ru').replaceAll(' ', '_'))
              .toLowerCase()
              .includes(text)
          : [
              'Europe/Berlin',
              'Asia/Tokyo',
              'Asia/Novosibirsk',
              'America/New_York',
              'Europe/London',
            ].includes(zone)),
    )
    .slice(0, 10)
})
const date = ref('')
const timeline = computed(() =>
  date.value ? schedule(date.value, base.value, cities.value) : [],
)
const index = ref(0)

watch(timeline, (slots) => {
  index.value = Math.max(0, Math.min(index.value, slots.length - 1))
})
const instant = computed(() => timeline.value[index.value]?.at ?? now.value)
const cards = computed(() =>
  cities.value.map((c) => ({ ...c, ...localInfo(c.zone, base.value, instant.value) })),
)

function saveList(list: City[], primary = base.value) {
  return run(() =>
    save({
      id: 'prefs',
      cities: list,
      base: list.some((c) => c.zone === primary) ? primary : (list[0]?.zone ?? ''),
    }),
  )
}

function move(i: number, by: number) {
  const list = [...cities.value]
  const [entry] = list.splice(i, 1)

  list.splice(i + by, 0, entry)

  return saveList(list)
}

function update(i: number, patch: Partial<City>) {
  return saveList(cities.value.map((c, j) => (i === j ? { ...c, ...patch } : c)))
}

function time(i: number, key: 'from' | 'to', event: Event) {
  const input = event.target as HTMLInputElement

  if (input.value) {
    return update(i, { [key]: input.valueAsNumber / 60000 })
  }
}

function selectDay(day: string) {
  const previous = date.value

  date.value = day

  if (!previous && day && timeline.value.length) {
    index.value = Math.floor((now.value - timeline.value[0].at) / 900000)
  }
}

function create() {
  return router.push({
    ...personalRoute('calendar'),
    query: { createAt: stamp(instant.value).slice(0, 16) },
  })
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button v-if="!date" @click="selectDay(localInfo(base, base, now).date)">
        {{ l('meeting') }}
      </button>
      <button v-else @click="date = ''">{{ l('clockNow') }}</button>
      <button class="primary" @click="create">{{ l('calendarCreate') }}</button>
    </template>
    <div v-if="ready" class="panel">
      <input
        v-model="query"
        type="search"
        :placeholder="l('findCity')"
        :aria-label="l('findCity')"
      />
      <div class="line">
        <button
          v-for="zone in choices"
          :key="zone"
          :title="zone"
          :disabled="cities.length >= 100"
          @click="saveList([...cities, city(zone)])"
        >
          + {{ cityName(zone, locale) }}
          <small v-if="query">{{ zone }}</small>
        </button>
        <small v-if="query && !choices.length">{{ l('empty') }}</small>
      </div>
    </div>
    <div v-if="date" class="panel">
      <div class="line">
        <input
          type="date"
          :value="date"
          :aria-label="l('date')"
          @change="selectDay(($event.target as HTMLInputElement).value)"
        />
        <strong>
          {{ cityName(base, locale) }} · {{ localInfo(base, base, instant).time }}
        </strong>
        <small>
          {{ l(timeline.some((slot) => slot.all) ? 'overlapHours' : 'noOverlap') }}
        </small>
      </div>
      <div v-for="(card, i) in cards" :key="card.zone" class="stack">
        <div class="line">
          <b>{{ cityName(card.zone, locale) }} · {{ card.time }}</b>
          <small>{{ card.date }}</small>
        </div>
        <div class="scale">
          <button
            v-for="(slot, n) in timeline"
            :key="slot.at"
            class="bare"
            :class="{ working: slot.available[i], common: slot.all, cursor: n === index }"
            :title="localInfo(card.zone, base, slot.at).time"
            tabindex="-1"
            @click="index = n"
          />
        </div>
      </div>
      <input
        type="range"
        min="0"
        :max="timeline.length - 1"
        v-model.number="index"
        :aria-label="l('meeting')"
      />
    </div>
    <div class="cities">
      <div class="panel" v-for="(card, i) in cards" :key="card.zone">
        <div class="line">
          <h2 class="grow">{{ cityName(card.zone, locale) }}</h2>
          <button
            :title="l('baseCity')"
            :aria-label="l('baseCity')"
            :aria-pressed="base === card.zone"
            @click="saveList(cities, card.zone)"
          >
            <Star :size="15" />
          </button>
          <button :aria-label="l('cityUp')" :disabled="i === 0" @click="move(i, -1)">
            <ChevronUp :size="15" />
          </button>
          <button
            :aria-label="l('cityDown')"
            :disabled="i === cards.length - 1"
            @click="move(i, 1)"
          >
            <ChevronDown :size="15" />
          </button>
          <button
            :aria-label="l('remove')"
            @click="saveList(cities.filter((c) => c.zone !== card.zone))"
          >
            <X :size="15" />
          </button>
        </div>
        <small>
          {{ card.zone }} · {{ base === card.zone ? l('baseCity') : card.offset }}
        </small>
        <div class="line">
          <strong class="number text-4xl">{{ card.time }}</strong>
          <span>
            {{ card.date }}
            {{ card.day === -1 ? l('prevDay') : card.day === 1 ? l('nextDay') : '' }}
          </span>
        </div>
        <div class="line">
          <span class="hint">{{ l('workHours') }}</span>
          <input
            v-for="key in ['from', 'to'] as const"
            :key="key"
            type="time"
            :value="hhmm(card[key])"
            :aria-label="$t('calendar.' + (key === 'from' ? 'start' : 'end'))"
            @change="time(i, key, $event)"
          />
        </div>
        <label>
          <input
            type="checkbox"
            :checked="card.today"
            @change="update(i, { today: !card.today })"
          />
          {{ l('showToday') }}
        </label>
      </div>
    </div>
  </ToolPage>
</template>

<style scoped>
.cities {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(345px, 100%), 1fr));
  gap: 16px;
}
.scale {
  display: flex;
  gap: 1px;
}
.scale button {
  height: 20px;
  flex: 1;
  background: var(--muted);
  border-radius: 2px;
}
.scale .working {
  background: #729ce986;
}
.scale .common {
  background: #22ac85;
}
.scale .cursor {
  outline: 2px solid var(--foreground);
  outline-offset: 1px;
  z-index: 1;
}
</style>
