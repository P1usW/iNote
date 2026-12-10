<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { Plus, Pencil } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { user } from '@/features/profiles/session'
import { documentRoute } from '@/navigation'
import { ask } from '@/ui/pageActions'
import { useBoard, type Column } from './boardModel'
import CardDetail from './CardDetail.vue'
import CardBadge from './CardBadge.vue'
import './board.css'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const model = useBoard(props.initial, user.value!.login)
const { board, byNumber } = model
const selected = computed(() => byNumber.value.get(Number(route.query.card)))
const detail = ref<InstanceType<typeof CardDetail>>()
const dragging = ref<number | null>(null)
const dropAt = ref<{ column: string; before: number | null } | null>(null)

const original = JSON.stringify(board)

function serialize() {
  const content = JSON.stringify(board)

  return content === original ? props.initial : content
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

function open(number?: number) {
  const target = documentRoute(String(route.params.folder), String(route.params.name))

  return router.push({ ...target, query: number ? { card: String(number) } : {} })
}

function editName(column?: Column, createCard = false) {
  const rename = column && !createCard

  ask({
    title: t(
      createCard ? 'todo.addCard' : rename ? 'todo.renameColumn' : 'todo.addColumn',
    ),
    text: rename ? column.name : '',
    confirm: t(rename ? 'apply' : 'create'),
    async submit(name) {
      if (column && createCard) {
        model.addCard(column, name)
      } else if (column) {
        column.name = name
      } else {
        model.addColumn(name)
      }
    },
  })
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
    @open="open"
    @back="open()"
  />
  <div v-else class="todo-board">
    <section
      v-for="column in board.columns"
      :key="column.id"
      class="todo-column"
      @dragover="dragOver($event, column)"
      @drop="drop($event, column)"
    >
      <header class="todo-column-heading">
        <h2>{{ column.name }}</h2>
        <span class="todo-count">{{ column.cards.length }}</span>
        <Button
          size="icon-xs"
          variant="ghost"
          :aria-label="t('todo.renameColumn')"
          @click="editName(column)"
        >
          <Pencil />
        </Button>
      </header>
      <div class="todo-stack">
        <button
          v-for="card in column.cards"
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
          @click="editName(column, true)"
        >
          <Plus />
          {{ t('todo.addCard') }}
        </Button>
      </div>
    </section>
    <Button variant="outline" size="sm" class="todo-add-column" @click="editName()">
      <Plus />
      {{ t('todo.addColumn') }}
    </Button>
  </div>
</template>
