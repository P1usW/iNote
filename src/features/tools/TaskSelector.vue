<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { TaskRef } from './activityModel'
import { taskLabel, taskId, taskRef, type TaskRow } from './taskCatalog'

const { t } = useI18n()
const props = defineProps<{ tasks: TaskRow[] }>()
const model = defineModel<TaskRef>()
const query = ref('')
const match = computed(() => props.tasks.find((r) => taskId(r) === taskId(model.value)))
const choices = computed(() =>
  props.tasks
    .filter((r) => taskLabel(r).toLowerCase().includes(query.value.toLowerCase()))
    .slice(0, 40),
)
</script>

<template>
  <div class="stack">
    <div v-if="model" class="line">
      <small>{{ match ? taskLabel(match) : t('trackGone') }}</small>
      <button
        type="button"
        @click="
          () => {
            model = undefined
            query = ''
          }
        "
      >
        ×
      </button>
    </div>
    <details v-else>
      <summary class="cursor-pointer text-sm">
        {{ t('trackTask') }} · {{ t('trackNone') }}
      </summary>
      <input type="search" class="w-full" v-model="query" :placeholder="t('trackFind')" />
      <div class="grid max-h-48 overflow-auto">
        <button
          type="button"
          v-for="r in choices"
          :key="taskId(r)"
          @click="model = taskRef(r)"
        >
          {{ taskLabel(r) }}
        </button>
      </div>
    </details>
  </div>
</template>
