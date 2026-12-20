<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { useI18n } from 'vue-i18n'
import { Plus } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import CardBadge from './CardBadge.vue'
import type { BoardModel } from './boardModel'

const props = defineProps<{ model: BoardModel }>()
const emit = defineEmits<{ create: []; open: [number: number] }>()
const { t } = useI18n()
const { board } = props.model

function schedule(number: number, id: string) {
  const column = board.columns.find((item) => item.id === id)

  if (column) {
    props.model.move(number, column)
  }
}
</script>

<template>
  <header class="board-list-heading">
    <h2>
      {{ t('todo.backlog') }}
      <span class="todo-count">{{ board.backlog.length }}</span>
    </h2>
    <Button size="sm" @click="emit('create')">
      <Plus />
      {{ t('todo.addCard') }}
    </Button>
  </header>
  <p v-if="!board.backlog.length" class="task-empty">{{ t('todo.emptyBacklog') }}</p>
  <ul v-else class="board-list">
    <li
      v-for="card in model.visible(board.backlog)"
      :key="card.number"
      class="backlog-row"
    >
      <button type="button" class="backlog-card" @click="emit('open', card.number)">
        <span class="todo-number">#{{ card.number }}</span>
        <strong>{{ card.title }}</strong>
        <span class="todo-badges">
          <CardBadge :value="card.kind" />
          <CardBadge :value="card.priority" />
        </span>
      </button>
      <AppSelect
        class="task-select"
        model-value=""
        :aria-label="t('todo.moveToColumn') + ' · #' + card.number"
        :disabled="!board.columns.length"
        @change="schedule(card.number, $event)"
        :options="[
          {
            value: '',
            disabled: true,
            label: t(board.columns.length ? 'todo.moveToColumn' : 'todo.noColumns'),
          },
          ...board.columns.map((c) => ({ value: c.id, label: c.name })),
        ]"
      />
    </li>
  </ul>
</template>
