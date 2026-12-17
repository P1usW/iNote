<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CalendarEvent } from '@/api'
import { textColor } from './calendarModel'

const props = defineProps<{
  event: CalendarEvent
  date: string
  mode: 'month' | 'week' | 'list'
}>()
const { t } = useI18n()
const time = computed(() => {
  const { event, date } = props

  if (event.allDay) {
    return t('calendar.allDay')
  }

  const from = event.start.startsWith(date) ? event.start.slice(11) : '00:00'
  const until = event.end.startsWith(date) ? event.end.slice(11) : '24:00'

  return from + '–' + until
})
</script>

<template>
  <button
    class="event-card"
    :class="mode"
    data-sound="dialog"
    :style="{ backgroundColor: event.color, color: textColor(event.color) }"
    :title="event.title + ' · ' + time"
    :aria-label="event.title + ', ' + time"
  >
    <span v-if="mode === 'month' && !event.allDay" class="event-clock">
      {{ time.slice(0, 5) }}
    </span>
    <strong>{{ event.id.startsWith('birthday-') ? '🎂 ' : '' }}{{ event.title }}</strong>
    <span
      v-if="mode === 'list' || (mode === 'week' && !event.allDay)"
      class="event-clock"
    >
      {{ time }}
    </span>
  </button>
</template>

<style scoped>
.event-card {
  display: flex;
  width: 100%;
  min-width: 0;
  overflow: hidden;
  border-radius: 5px;
  padding: 2px 6px;
  text-align: left;
  font-size: 12px;
  line-height: 16px;
  align-items: center;
  gap: 5px;
  box-shadow: inset 0 0 0 1px #80808030;
}
.event-card:hover,
.event-card:focus-visible {
  box-shadow: inset 0 0 0 1px currentColor;
  z-index: 3;
}
.event-card strong,
.event-clock {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-weight: 550;
}
.event-clock {
  flex: none;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  font-weight: 450;
}
.week {
  position: absolute;
  flex-direction: column;
  align-items: stretch;
  gap: 0;
  padding: 3px 5px;
}
.week strong {
  flex: none;
}
.list {
  padding: 8px 10px;
  font-size: 14px;
  justify-content: space-between;
}
.list strong {
  white-space: normal;
  overflow-wrap: anywhere;
}
@container day-cell (width < 92px) {
  .event-card.month .event-clock {
    display: none;
  }
}
</style>
