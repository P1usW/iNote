<script setup lang="ts">
import { useRetained } from '@/ui/useRetained'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { ownDocument } from '../useDocument'
import { useI18n } from 'vue-i18n'
import { Plus, Pencil } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { user } from '@/features/profiles/session'
import { documentRoute } from '@/navigation'
import { ask } from '@/ui/pageActions'
import { useBoard, type Column, type NewCard, taskTypes, priorities } from './boardModel'
import { words as w } from '@/i18n'
import GanttView from '../studio/GanttView.vue'
import { overdue } from '../studio/planModel'
import BoardCalendar from './BoardCalendar.vue'
import CreateCardDialog from './CreateCardDialog.vue'
import CardDetail from './CardDetail.vue'
import CardBadge from './CardBadge.vue'
import BoardSettings from './BoardSettings.vue'
import BoardBacklog from './BoardBacklog.vue'
import './board.css'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const { t } = useI18n()
const doc = ownDocument()
const cryptoId = () => crypto.randomUUID()
const router = useRouter()
const model = useBoard(props.initial, user.value!.login)
const { board, byNumber, filters: f, visible } = model
const allTasks = computed(() => Array.from(byNumber.value.values(), (x) => x.card))
const tasks = computed(() => visible(allTasks.value))
const filtering = ref(false)
const filtered = computed(() => Object.values(f).some(Boolean))
const creation = ref<{ column: Column | null } | null>(null)
const { shown: displayCreation, release } = useRetained(creation)

watch(
  () => doc.query.value,
  () => {
    creation.value = null
  },
)
const tab = computed(() => {
  const view = doc.query.value.view

  return view === 'backlog' ||
    view === 'settings' ||
    view === 'calendar' ||
    view === 'gantt'
    ? view
    : 'board'
})
const selected = computed(() => byNumber.value.get(Number(doc.query.value.card)))
const detail = ref<InstanceType<typeof CardDetail>>()
const dragging = ref<number | null>(null)
const dropAt = ref<{ column: string; before: number | null } | null>(null)

let original: string | null = JSON.stringify(board)

function serialize() {
  const content = JSON.stringify(board)

  if (content === original) {
    return props.initial
  }

  original = null

  return content
}

watch(
  board,
  () => {
    emit('change', serialize())
  },
  { flush: 'post' },
)

function read() {
  detail.value?.syncDescription()

  // A router guard or Ctrl+S can run before Vue delivers the model watcher.
  return serialize()
}

defineExpose({ read })

function navigate(view: string, number?: number) {
  const target = documentRoute(doc.location.value!.folder, doc.location.value!.name)

  return router.push({
    ...target,
    query: {
      view: view === 'board' ? undefined : view,
      card: number === undefined ? undefined : String(number),
    },
  })
}

function open(number?: number) {
  return navigate(tab.value, number)
}

function editColumn(column?: Column) {
  ask({
    editor: true,
    title: t(column ? 'todo.renameColumn' : 'todo.addColumn'),
    text: column?.name ?? '',
    confirm: t(column ? 'apply' : 'create'),
    async submit(name) {
      if (column) {
        column.name = name
      } else {
        model.addColumn(name)
      }
    },
  })
}

function createCard(fields: NewCard) {
  if (creation.value) {
    model.addCard(creation.value.column, fields)
    creation.value = null
  }
}

function dragStart(event: DragEvent, number: number) {
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', String(number))
  }

  dragging.value = number
}

function locate(event: DragEvent) {
  const container = event.currentTarget as HTMLElement
  const cards = container.querySelectorAll<HTMLElement>('[data-card]')

  for (const card of cards) {
    const rect = card.getBoundingClientRect()

    if (event.clientY < rect.top + rect.height / 2) {
      return Number(card.dataset.card)
    }
  }

  return null
}

function dragOver(event: DragEvent, column: Column) {
  if (dragging.value !== null) {
    event.preventDefault()
    dropAt.value = { column: column.id, before: locate(event) }
  }
}

function endDrag() {
  dragging.value = null
  dropAt.value = null
}

function drop(event: DragEvent, column: Column) {
  if (dragging.value !== null) {
    event.preventDefault()
    model.move(dragging.value, column, locate(event))
  }

  endDrag()
}
</script>

<template>
  <CardDetail
    v-if="selected"
    :key="selected.card.number"
    ref="detail"
    :model="model"
    :card="selected.card"
    :column="selected.column"
    :back-label="
      t(
        tab === 'backlog'
          ? 'todo.backToBacklog'
          : tab === 'settings'
            ? 'todo.boardSettings'
            : 'todo.back',
      )
    "
    @open="open"
    @back="open()"
  />
  <Tabs
    v-else
    class="board-tabs"
    :model-value="tab"
    @update:model-value="navigate(String($event))"
  >
    <TabsList class="board-tab-list" :aria-label="t('board')">
      <TabsTrigger value="board">{{ t('board') }}</TabsTrigger>
      <TabsTrigger value="backlog">{{ t('todo.backlog') }}</TabsTrigger>
      <TabsTrigger value="calendar">{{ w.calendar }}</TabsTrigger>
      <TabsTrigger value="gantt">{{ w.gantt }}</TabsTrigger>
      <TabsTrigger value="settings">{{ t('todo.boardSettings') }}</TabsTrigger>
    </TabsList>
    <div v-if="tab !== 'settings'" class="studio-bar text-xs board-filters">
      <input v-model="f.search" style="width: 145px" :placeholder="w.search" />
      <button :class="{ active: filtering || filtered }" @click="filtering = !filtering">
        {{ w.filter }} · {{ tasks.length }} / {{ allTasks.length }}
      </button>
      <template v-if="filtering">
        <AppSelect
          v-model="f.kind"
          :options="[
            { value: '', label: w.kind },
            ...taskTypes.map((value) => ({ value, label: t('todo.' + value) })),
          ]"
        />
        <AppSelect
          v-model="f.priority"
          :options="[
            { value: '', label: t('todo.priority') },
            ...priorities.map((value) => ({ value, label: t('todo.' + value) })),
          ]"
        />
        <AppSelect
          v-model="f.tag"
          :options="[
            { value: '', label: w.tags },
            ...board.tags.map((tag) => ({ value: tag.id, label: tag.name })),
          ]"
        />
        <AppSelect
          v-model="f.sort"
          :options="[
            { value: '', label: w.sort },
            { value: 'priority', label: t('todo.priority') },
            { value: 'due', label: w.to },
          ]"
        />
        <input v-model="f.from" :aria-label="w.from" type="date" />
        –
        <input v-model="f.to" :aria-label="w.to" type="date" />
        <label>
          <input v-model="f.late" type="checkbox" />
          {{ w.overdue }}
        </label>
        <button
          @click="
            Object.assign(f, {
              search: '',
              kind: '',
              priority: '',
              tag: '',
              from: '',
              to: '',
              late: false,
              sort: '',
            })
          "
        >
          {{ w.reset }}
        </button>
      </template>
    </div>
    <TabsContent value="calendar" class="min-h-0 flex-1 overflow-auto">
      <BoardCalendar :tasks="tasks" @open="open" />
    </TabsContent>
    <TabsContent value="gantt" class="min-h-0 flex-1 flex flex-col">
      <GanttView
        board
        :tasks="tasks"
        :all-tasks="allTasks"
        :links="board.links"
        @open="open"
      />
    </TabsContent>
    <TabsContent value="board" class="todo-board">
      <section
        v-for="column in board.columns"
        :key="column.id"
        class="todo-column"
        @dragover="dragOver($event, column)"
        @drop="drop($event, column)"
      >
        <header class="todo-column-heading">
          <h2>{{ column.name }}</h2>
          <span class="todo-count">{{ visible(column.cards).length }}</span>
          <Button
            size="icon-xs"
            variant="ghost"
            :aria-label="t('todo.renameColumn')"
            @click="editColumn(column)"
          >
            <Pencil />
          </Button>
        </header>
        <div class="todo-stack">
          <button
            v-for="card in visible(column.cards)"
            :key="card.number"
            type="button"
            class="todo-card"
            :data-card="card.number"
            draggable="true"
            :class="{
              dragging: dragging === card.number,
              'drop-before': dropAt?.before === card.number,
            }"
            @dragstart="dragStart($event, card.number)"
            @dragend="endDrag"
            @click="open(card.number)"
          >
            <span class="todo-number">#{{ card.number }}</span>
            <strong>{{ card.title }}</strong>
            <span class="todo-badges">
              <CardBadge :value="card.kind" />
              <CardBadge :value="card.priority" />
              <span
                v-for="tag in board.tags.filter((a) => card.tags.includes(a.id))"
                :key="tag.id"
                :style="{ color: tag.color }"
              >
                ● {{ tag.name }}
              </span>
              <small :class="{ 'text-destructive': overdue(card) }">
                {{ card.start }} {{ card.due ? '→ ' + card.due : '' }}
                {{ card.done ? '✓' : card.progress ? card.progress + '%' : '' }}
                {{ card.parent ? '↳ #' + card.parent : '' }}
              </small>
            </span>
          </button>
          <div
            class="todo-end"
            :class="{
              'drop-before': dropAt?.column === column.id && dropAt.before === null,
            }"
          ></div>
          <Button
            variant="ghost"
            size="sm"
            class="todo-add-card"
            @click="creation = { column }"
          >
            <Plus />
            {{ t('todo.addCard') }}
          </Button>
        </div>
      </section>
      <Button variant="outline" size="sm" class="todo-add-column" @click="editColumn()">
        <Plus />
        {{ t('todo.addColumn') }}
      </Button>
    </TabsContent>
    <TabsContent value="backlog" class="board-list-page">
      <BoardBacklog :model="model" @create="creation = { column: null }" @open="open" />
    </TabsContent>
    <TabsContent value="settings" class="board-list-page">
      <BoardSettings :model="model" @edit="editColumn" />
      <h2 class="mt-5">{{ w.tags }}</h2>
      <div v-for="tag in board.tags" :key="tag.id" class="studio-bar">
        <input v-model="tag.color" type="color" />
        <input v-model="tag.name" />
        <button
          @click="
            () => {
              board.tags.splice(board.tags.indexOf(tag), 1)
              byNumber.forEach(
                (e) => (e.card.tags = e.card.tags.filter((a) => a !== tag.id)),
              )
              f.tag = ''
            }
          "
        >
          {{ w.remove }}
        </button>
      </div>
      <Button
        class="mt-3"
        @click="board.tags.push({ id: cryptoId(), color: '#419579', name: w.tags })"
      >
        + {{ w.add }}
      </Button>
    </TabsContent>
    <CreateCardDialog
      v-if="displayCreation"
      :open="!!creation"
      @closed="release"
      @create="createCard"
      @close="creation = null"
    />
  </Tabs>
</template>
