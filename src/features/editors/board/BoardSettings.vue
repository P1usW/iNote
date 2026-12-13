<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { GripVertical, Pencil, Plus, Trash2 } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { ask } from '@/ui/pageActions'
import type { BoardModel, Column } from './boardModel'
import { useColumnDrag } from './useColumnDrag'

const props = defineProps<{ model: BoardModel }>()
const emit = defineEmits<{ edit: [column?: Column] }>()
const { t } = useI18n()
const { board } = props.model
const { list, drag, start, move, finish, interrupted, rowStyle } = useColumnDrag(
  props.model.reorderColumn,
)

function remove(column: Column) {
  ask({
    editor: true,
    title: t('todo.removeColumn', { name: column.name }),
    description: t('todo.removeColumnHint', { count: column.cards.length }),
    confirm: t('remove'),
    danger: true,
    async submit() {
      props.model.removeColumn(column)
    },
  })
}
</script>

<template>
  <header class="board-list-heading">
    <h2>{{ t('todo.columns') }}</h2>
    <Button size="sm" variant="outline" @click="emit('edit')">
      <Plus />
      {{ t('todo.addColumn') }}
    </Button>
  </header>
  <p v-if="!board.columns.length" class="task-empty">{{ t('todo.noColumns') }}</p>
  <ol
    v-else
    ref="list"
    class="board-list"
    :class="{ 'sorting-columns': drag }"
    @pointermove="move"
    @pointerup="finish"
    @pointercancel="interrupted"
    @lostpointercapture.self="interrupted"
  >
    <li
      v-for="(column, index) in board.columns"
      :key="column.id"
      class="board-settings-row"
      :class="{ 'sorting-row': drag?.id === column.id }"
      :style="rowStyle(index)"
      @pointerdown="start($event, column.id, index)"
    >
      <button
        type="button"
        class="column-grip"
        :aria-label="t('todo.dragColumn', { name: column.name })"
        :title="t('todo.dragColumn', { name: column.name })"
        :disabled="board.columns.length < 2"
        @keydown.up.prevent="!drag && model.reorderColumn(column.id, index - 1)"
        @keydown.down.prevent="!drag && model.reorderColumn(column.id, index + 1)"
      >
        <GripVertical :size="16" />
      </button>
      <span class="column-name">{{ column.name }}</span>
      <span class="todo-count">{{ column.cards.length }}</span>
      <div class="column-actions" @pointerdown.stop>
        <Button
          size="icon-sm"
          variant="ghost"
          :aria-label="t('todo.renameColumn') + ' · ' + column.name"
          :title="t('todo.renameColumn')"
          @click="emit('edit', column)"
        >
          <Pencil />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          :aria-label="t('todo.removeColumn', { name: column.name })"
          :title="t('todo.removeColumn', { name: column.name })"
          @click="remove(column)"
        >
          <Trash2 />
        </Button>
      </div>
    </li>
  </ol>
</template>
