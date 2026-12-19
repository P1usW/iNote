<script setup lang="ts">
import { computed } from 'vue'
import { words as w } from '@/i18n'
import { canParent, percent, setDate, type Task } from './planModel'

const props = defineProps<{ task: Task; tasks: Task[] }>()
const row = computed(() => props.task)
</script>

<template>
  <label v-for="k in ['start', 'due'] as const" :key="k">
    {{ k === 'start' ? w.from : w.to }}
    <input
      class="task-select"
      type="date"
      :value="row[k]"
      @change="setDate(row, k, ($event.target as HTMLInputElement).value)"
    />
  </label>
  <label>
    {{ w.parent }}
    <select v-model="row.parent" class="task-select">
      <option :value="0">—</option>
      <option
        v-for="p in tasks.filter((a) => canParent(tasks, row.number, a.number))"
        :key="p.number"
        :value="p.number"
      >
        #{{ p.number }} {{ p.title }}
      </option>
    </select>
  </label>
  <label>
    {{ w.progress }} · {{ row.progress ?? 0 }}%
    <input
      type="range"
      min="0"
      max="100"
      :value="row.progress ?? 0"
      @input="percent(row, Number(($event.target as HTMLInputElement).value))"
    />
  </label>
  <label style="display: flex; align-items: center">
    <input
      type="checkbox"
      :checked="row.done"
      @change="percent(row, row.done ? 0 : 100)"
    />
    {{ w.finished }}
  </label>
  <label style="display: flex; align-items: center">
    <input
      v-model="row.milestone"
      type="checkbox"
      @change="setDate(row, 'start', row.start || row.due || '')"
    />
    {{ w.milestone }}
  </label>
</template>
