<script setup lang="ts">
import { ref, computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { words as w } from '@/i18n'
import { currentDay, day, iso, moveTask, overdue, type Task } from '../studio/planModel'

const props = defineProps<{ tasks: Task[] }>()

defineEmits<{ open: [n: number] }>()
const { locale } = useI18n()
const month = ref(currentDay().slice(0, 7))
const first = computed(() => day(month.value + '-01'))
const dates = computed(() =>
  Array.from({ length: 42 }, (_, i) => iso(first.value - ((first.value + 3) % 7) + i)),
)

function shift(n: number) {
  const d = new Date(month.value + '-01T00:00Z')

  d.setUTCMonth(d.getUTCMonth() + n)
  month.value = d.toISOString().slice(0, 7)
}

const drag = ref<Task>()

function drop(date: string) {
  if (drag.value) {
    moveTask(drag.value, date)
    drag.value = undefined
  }
}

function tasksOn(date: string) {
  return props.tasks.filter(
    (t) => (t.start || t.due || '') <= date && (t.due || t.start || '') >= date,
  )
}
</script>

<template>
  <div class="studio">
    <div class="bar">
      <button @click="shift(-1)">←</button>
      <strong>
        {{
          new Date(month + '-01T00:00').toLocaleString(locale, {
            month: 'long',
            year: 'numeric',
          })
        }}
      </strong>
      <button @click="shift(1)">→</button>
      <button @click="month = currentDay().slice(0, 7)">{{ w.today }}</button>
    </div>
    <div class="bar">
      {{ w.unscheduled }}
      <button
        v-for="task in tasks.filter((t) => !t.start && !t.due)"
        :key="task.number"
        draggable="true"
        @dragstart="drag = task"
        @dragend="drag = undefined"
        @click="$emit('open', task.number)"
      >
        {{ task.title }}
      </button>
    </div>
    <div class="month">
      <div
        v-for="date in dates"
        :key="date"
        :class="{ other: !date.startsWith(month), now: date === currentDay() }"
        @dragover.prevent
        @drop.prevent="drop(date)"
      >
        <small>
          {{
            new Date(date + 'T00:00').toLocaleDateString(locale, {
              day: 'numeric',
              weekday: 'short',
            })
          }}
        </small>
        <button
          v-for="task in tasksOn(date)"
          :key="task.number"
          :class="{ 'text-destructive': overdue(task) }"
          draggable="true"
          @dragstart="drag = task"
          @dragend="drag = undefined"
          @click="$emit('open', task.number)"
        >
          {{ task.title }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.month {
  display: grid;
  grid-template-columns: repeat(7, minmax(95px, 1fr));
  min-width: 665px;
}
.month > div {
  padding: 7px;
  min-height: 100px;
  border: 1px solid var(--border);
}
.month button {
  display: block;
  width: 100%;
  text-align: left;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  margin-top: 3px;
  background: var(--muted);
}
.other {
  opacity: 0.6;
}
.now {
  outline: 2px solid var(--ring);
  outline-offset: -2px;
}
</style>
