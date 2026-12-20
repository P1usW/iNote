<script setup lang="ts">
import { useRetained } from '@/ui/useRetained'
import { computed, ref } from 'vue'
import { useElementSize } from '@vueuse/core'
import { useI18n } from 'vue-i18n'
import { Plus } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import type { CalendarEvent } from '@/api'
import type { CalendarDay } from './calendarModel'
import EventCard from './EventCard.vue'

const props = defineProps<{ days: CalendarDay[] }>()
const emit = defineEmits<{ create: [date: string]; edit: [event: CalendarEvent] }>()
const { t } = useI18n()
const grid = ref<HTMLElement>()
const { height } = useElementSize(grid)
const rows = computed(() => Math.ceil(props.days.length / 7))
const capacity = computed(() =>
  Math.max(2, Math.floor(((height.value - 32) / rows.value - 36) / 22)),
)
const selected = ref('')
const agenda = computed(() => props.days.find((day) => day.date === selected.value))
const { shown: displayAgenda, release } = useRetained(agenda)

function shown(day: CalendarDay) {
  return day.events.length > capacity.value ? capacity.value - 1 : day.events.length
}

function edit(event: CalendarEvent) {
  selected.value = ''
  emit('edit', event)
}

function create(date: string) {
  selected.value = ''
  emit('create', date)
}
</script>

<template>
  <div ref="grid" class="calendar-scroll">
    <div
      class="month-grid"
      :style="{ gridTemplateRows: '32px repeat(' + rows + ', minmax(80px, 1fr))' }"
    >
      <div v-for="day in days.slice(0, 7)" :key="day.weekday" class="weekday">
        {{ day.weekday }}
      </div>
      <div
        v-for="day in days"
        :key="day.date"
        class="day-cell"
        :class="{ outside: !day.inMonth }"
      >
        <button
          class="day-add"
          :aria-label="t('calendar.addAt', { date: day.label })"
          data-sound="dialog"
          @click="create(day.date)"
        >
          <span :aria-current="day.isToday ? 'date' : undefined">{{ day.number }}</span>
          <Plus />
        </button>
        <EventCard
          v-for="event in day.events.slice(0, shown(day))"
          :key="event.id"
          :event="event"
          :date="day.date"
          mode="month"
          @click="edit(event)"
        />
        <button
          v-if="day.events.length > shown(day)"
          class="more-events"
          data-sound="dialog"
          @click="selected = day.date"
        >
          {{ t('calendar.more', { count: day.events.length - shown(day) }) }}
        </button>
      </div>
    </div>
  </div>
  <Dialog :open="!!agenda" @update:open="selected = ''">
    <DialogContent
      v-if="displayAgenda"
      @close-auto-focus="release"
      class="max-h-[90vh] overflow-auto"
      data-ui-sounds
      :aria-describedby="undefined"
    >
      <DialogTitle class="pr-6">{{ displayAgenda.label }}</DialogTitle>
      <div class="grid min-w-0 gap-1">
        <EventCard
          v-for="event in displayAgenda.events"
          :key="event.id"
          :event="event"
          :date="displayAgenda.date"
          mode="list"
          @click="edit(event)"
        />
      </div>
      <Button variant="outline" data-sound="dialog" @click="create(displayAgenda.date)">
        <Plus />
        {{ t('calendar.event') }}
      </Button>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.month-grid {
  min-height: 100%;
  overflow: clip;
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  border: 1px solid var(--border);
  border-radius: 12px;
}
.weekday {
  position: sticky;
  top: 0;
  z-index: 4;
  text-align: center;
  line-height: 32px;
  text-transform: capitalize;
  font-weight: 550;
  font-size: 12px;
  color: var(--muted-foreground);
  background: var(--muted);
}
.day-cell {
  position: relative;
  container: day-cell / inline-size;
  background: var(--background);
  border-top: 1px solid var(--border);
  padding: 31px 4px 3px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.day-cell:not(:nth-child(7n)) {
  border-right: 1px solid var(--border);
}
.day-cell.outside {
  background: color-mix(in srgb, var(--muted) 55%, var(--background));
  color: var(--muted-foreground);
}
.day-add {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  padding: 4px 6px;
  font-size: 13px;
  font-weight: 500;
  outline-offset: -2px;
}
.day-add span {
  width: 23px;
  height: 23px;
  line-height: 23px;
  border-radius: 50%;
}
.day-add span[aria-current] {
  background: var(--primary);
  color: var(--primary-foreground);
}
.day-add svg {
  width: 14px;
  margin-right: 2px;
  opacity: 0;
}
.day-add:hover,
.day-add:focus-visible {
  background: color-mix(in srgb, var(--muted) 65%, transparent);
}
.day-add:hover svg,
.day-add:focus-visible svg {
  opacity: 0.6;
}
.event-card,
.more-events {
  position: relative;
}
.more-events {
  color: var(--muted-foreground);
  text-align: left;
  border-radius: 5px;
  font-size: 11px;
  font-weight: 550;
  line-height: 20px;
  padding-left: 5px;
}
.more-events:hover {
  background: var(--muted);
  color: var(--foreground);
}
</style>
