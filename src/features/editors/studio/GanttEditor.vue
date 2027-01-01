<script setup lang="ts">
import { ref } from 'vue'
import { words as w } from '@/i18n'
import { type Task, type Link, currentDay } from './planModel'
import { useStudio } from './studio'
import { ownDocument } from '../useDocument'
import GanttView from './GanttView.vue'

const props = defineProps<{ initial: string }>()
const doc = ownDocument()
const emit = defineEmits<{ change: [content: string] }>()
const { model, read, travel } = useStudio<{
  nextNumber: number
  tasks: Task[]
  links: Link[]
}>(props.initial, emit)

defineExpose({ read })
const title = ref('')

function add() {
  if (!title.value.trim()) {
    return
  }

  const day = currentDay()

  model.value.tasks.push({
    number: model.value.nextNumber++,
    title: title.value.trim(),
    start: day,
    due: day,
    parent: 0,
  })
  title.value = ''
}

function remove(n: number) {
  const data = model.value

  data.tasks = data.tasks.filter((t) => t.number !== n)

  for (const row of data.tasks) {
    if (row.parent === n) {
      row.parent = 0
    }
  }

  data.links = data.links.filter((l) => l.source !== n && l.target !== n)
}
</script>

<template>
  <div class="studio">
    <form class="bar" @submit.prevent="add">
      <input v-model="title" :placeholder="w.task" />
      <button class="active">+ {{ w.add }}</button>
      <span class="spacer" />
      <button type="button" @click="travel()">↶</button>
      <button type="button" @click="travel(true)">↷</button>
    </form>
    <GanttView
      :tasks="model.tasks"
      :links="model.links"
      :focus-task="Number(doc.query.value.card)"
      @remove="remove"
    />
  </div>
</template>
