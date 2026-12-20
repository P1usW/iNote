<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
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
import CardDescriptionEditor from './CardDescriptionEditor.vue'
import {
  priorities,
  taskTypes,
  type NewCard,
  type Priority,
  type TaskType,
} from './boardModel'

defineProps<{ open: boolean }>()
const emit = defineEmits<{ closed: []; create: [fields: NewCard]; close: [] }>()
const { t } = useI18n()
const title = ref('')
const kind = ref<TaskType>('task')
const priority = ref<Priority>('normal')
const descriptionEditor = ref<InstanceType<typeof CardDescriptionEditor>>()

function submit() {
  const trimmedTitle = title.value.trim()

  if (trimmedTitle) {
    const description = descriptionEditor.value?.read() ?? ''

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
    :open="open"
    @update:open="
      (open) => {
        if (!open) {
          emit('close')
        }
      }
    "
  >
    <DialogContent
      @close-auto-focus="emit('closed')"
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
          <CardDescriptionEditor ref="descriptionEditor" initial="">
            <h3>{{ t('todo.description') }}</h3>
          </CardDescriptionEditor>
        </section>
        <div class="create-card-properties">
          <label>
            {{ t('todo.type') }}
            <AppSelect
              v-model="kind"
              class="task-select"
              :aria-label="t('todo.type')"
              :options="taskTypes.map((value) => ({ value, label: t('todo.' + value) }))"
            />
          </label>
          <label>
            {{ t('todo.priority') }}
            <AppSelect
              v-model="priority"
              class="task-select"
              :aria-label="t('todo.priority')"
              :options="priorities.map((value) => ({ value, label: t('todo.' + value) }))"
            />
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
