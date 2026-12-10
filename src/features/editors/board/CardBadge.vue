<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import {
  ArrowDown,
  ArrowUp,
  BookOpen,
  Bug,
  CheckSquare,
  ChevronsUp,
  Equal,
  Sparkles,
  TrendingUp,
} from '@lucide/vue'
import type { Priority, TaskType } from './boardModel'

defineProps<{ value: Priority | TaskType }>()
const { t } = useI18n()
const icons = {
  task: CheckSquare,
  bug: Bug,
  feature: Sparkles,
  improvement: TrendingUp,
  story: BookOpen,
  low: ArrowDown,
  normal: Equal,
  high: ArrowUp,
  critical: ChevronsUp,
}
</script>

<template>
  <span class="todo-badge" :data-value="value">
    <component :is="icons[value]" />
    {{ t('todo.' + value) }}
  </span>
</template>
