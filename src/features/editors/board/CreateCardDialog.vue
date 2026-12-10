<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogFooter,
} from '@/components/ui/dialog'
import { report } from '@/ui/feedback'
import MarkdownEditor from '../MarkdownEditor.vue'
import {
  priorities,
  taskTypes,
  type NewCard,
  type Priority,
  type TaskType,
} from './boardModel'

const emit = defineEmits<{ create: [fields: NewCard]; close: [] }>()
const { t } = useI18n()
const title = ref('')
const kind = ref<TaskType>('task')
const priority = ref<Priority>('normal')
const markdown = ref<InstanceType<typeof MarkdownEditor>>()

function submit() {
  const trimmedTitle = title.value.trim()

  if (trimmedTitle) {
    const description = markdown.value?.read() ?? ''

    emit('create', {
      title: trimmedTitle,
      description,
      kind: kind.value,
      priority: priority.value,
    })
  }
}
</script>

<template>
  <Dialog
    :open="true"
    @update:open="
      (open) => {
        if (!open) {
          emit('close')
        }
      }
    "
  >
    <DialogContent
      class="create-card-dialog sm:max-w-xl"
      :aria-describedby="undefined"
      :show-close-button="false"
    >
      <DialogHeader>
        <DialogTitle>{{ t('todo.addCard') }}</DialogTitle>
      </DialogHeader>
      <div class="create-card-fields">
        <form id="create-card" @submit.prevent="submit">
          <label for="create-card-title">{{ t('todo.title') }}</label>
          <Input
            id="create-card-title"
            v-model="title"
            maxlength="220"
            required
            autofocus
          />
        </form>
        <section :aria-label="t('todo.description')">
          <h3>{{ t('todo.description') }}</h3>
          <div class="task-markdown">
            <MarkdownEditor ref="markdown" initial="" @error="report" />
          </div>
        </section>
        <div class="create-card-properties">
          <label>
            {{ t('todo.type') }}
            <select v-model="kind" class="task-select" :aria-label="t('todo.type')">
              <option v-for="type in taskTypes" :key="type" :value="type">
                {{ t('todo.' + type) }}
              </option>
            </select>
          </label>
          <label>
            {{ t('todo.priority') }}
            <select
              v-model="priority"
              class="task-select"
              :aria-label="t('todo.priority')"
            >
              <option v-for="item in priorities" :key="item" :value="item">
                {{ t('todo.' + item) }}
              </option>
            </select>
          </label>
        </div>
      </div>
      <DialogFooter>
        <Button type="button" variant="outline" @click="emit('close')">
          {{ t('cancel') }}
        </Button>
        <Button type="submit" form="create-card" :disabled="!title.trim()">
          {{ t('create') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
