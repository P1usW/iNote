<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CalendarEvent } from '@/api'
import { type CalendarDay, positionEvents, timeLabel } from './calendarModel'
import EventCard from './EventCard.vue'

const props = defineProps<{ days: CalendarDay[] }>()

defineEmits<{
  create: [date: string, hour: number, allDay?: boolean]
  edit: [event: CalendarEvent]
}>()
const { t } = useI18n()
const grid = ref<HTMLElement>()
const columns = computed(() =>
  props.days.map((day) => ({
    ...day,
    allDay: day.events.filter((event) => event.allDay),
    timed: positionEvents(day),
  })),
)
const gridStyle = computed(() => {
  const widths = columns.value.map(({ timed }) =>
    timed.reduce((width, slot) => Math.max(width, slot.columns * 86), 94),
  )

  return {
    '--columns':
      '62px ' + widths.map((width) => 'minmax(' + width + 'px, 1fr)').join(' '),
    minWidth: widths.reduce((total, width) => total + width, 62) + 'px',
  }
})

onMounted(() => {
  const hour = grid.value?.querySelector('.hour')

  if (grid.value && hour) {
    grid.value.scrollTop = hour.getBoundingClientRect().height * 7
  }
})
</script>

<template>
  <div ref="grid" class="week-scroll">
    <div class="week-grid" :style="gridStyle">
      <div class="week-head">
        <div />
        <button
          v-for="day in days"
          :key="day.date"
          class="week-date"
          :aria-label="t('calendar.addAt', { date: day.label })"
          data-sound="dialog"
          @click="$emit('create', day.date, 9)"
        >
          {{ day.weekday }}
          <span :aria-current="day.isToday ? 'date' : undefined">{{ day.number }}</span>
        </button>
        <span class="all-day-label">{{ t('calendar.allDay') }}</span>
        <div v-for="day in columns" :key="day.date" class="all-day-events">
          <button
            class="all-day-add"
            data-sound="dialog"
            :aria-label="
              t('calendar.addAt', { date: day.label }) + ', ' + t('calendar.allDay')
            "
            @click="$emit('create', day.date, 0, true)"
          />
          <EventCard
            v-for="event in day.allDay"
            :key="event.id"
            :event="event"
            :date="day.date"
            mode="month"
            @click="$emit('edit', event)"
          />
        </div>
      </div>
      <div class="time-labels">
        <div v-for="n in 24" :key="n" class="hour">{{ timeLabel(n - 1) }}</div>
      </div>
      <div
        v-for="day in columns"
        :key="day.date"
        class="day-column"
        :class="{ today: day.isToday }"
      >
        <button
          v-for="n in 24"
          :key="n"
          class="hour"
          :aria-label="t('calendar.addAt', { date: day.label + ', ' + timeLabel(n - 1) })"
          data-sound="dialog"
          @click="$emit('create', day.date, n - 1)"
        />
        <EventCard
          v-for="slot in day.timed"
          :key="slot.event.id"
          :event="slot.event"
          :date="day.date"
          mode="week"
          :style="{
            top: slot.start / 14.4 + '%',
            height: 'calc(' + (slot.end - slot.start) / 14.4 + '% - 1px)',
            left: 'calc(' + (slot.column / slot.columns) * 100 + '% + 1px)',
            width: 'calc(' + 100 / slot.columns + '% - 2px)',
          }"
          @click="$emit('edit', slot.event)"
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.week-scroll {
  overflow: auto;
  border-radius: 12px;
  border: 1px solid var(--border);
  flex: 1;
  min-height: 0;
}
.week-grid,
.week-head {
  display: grid;
  grid-template-columns: var(--columns);
}
.week-head {
  grid-column: 1 / -1;
  position: sticky;
  top: 0;
  z-index: 5;
  background: var(--background);
  box-shadow: 0 1px var(--border);
}
.week-date,
.week-head > div:first-child {
  font-size: 12px;
  text-transform: capitalize;
  padding: 6px 0;
  background: var(--muted);
  font-weight: 500;
  outline-offset: -2px;
}
.week-date span {
  display: inline-block;
  font-size: 13px;
  line-height: 24px;
  width: 24px;
  border-radius: 50%;
}
.week-date span[aria-current],
.week-date:hover span {
  background: var(--primary);
  color: var(--primary-foreground);
}
.time-labels,
.week-head > div:first-child,
.all-day-label {
  position: sticky;
  left: 0;
  z-index: 4;
}
.time-labels,
.all-day-label {
  background: var(--background);
  font-size: 11px;
  text-align: center;
  font-variant-numeric: tabular-nums;
  color: var(--muted-foreground);
}
.all-day-label {
  display: grid;
  place-items: center;
  line-height: 1.2;
}
.all-day-events,
.day-column {
  position: relative;
  border-left: 1px solid var(--border);
}
.all-day-events {
  min-height: 32px;
  max-height: 16vh;
  overflow: auto;
  padding: 4px 2px;
}
.all-day-events .event-card {
  position: relative;
  margin-bottom: 2px;
}
.all-day-add {
  position: absolute;
  inset: 0;
  outline-offset: -2px;
}
.day-column.today {
  background: color-mix(in srgb, var(--muted) 40%, transparent);
}
.hour {
  display: block;
  width: 100%;
  height: 66px;
  padding-top: 3px;
  border-bottom: 1px solid var(--border);
  outline-offset: -2px;
}
.hour:is(button):hover,
.all-day-add:hover {
  background: var(--muted);
}
.week-scroll button {
  scroll-margin-top: calc(16vh + 36px);
  scroll-margin-left: 62px;
}
</style>
