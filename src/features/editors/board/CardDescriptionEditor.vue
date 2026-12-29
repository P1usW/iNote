<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { FileInput } from '@lucide/vue'
import { api } from '@/api'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog'
import { folderIndex } from '@/features/workspace/folders'
import { report } from '@/ui/feedback'
import MarkdownEditor from '../MarkdownEditor.vue'
import { ownDocument } from '../useDocument'

const activeDocument = ownDocument()

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [text: string]; blur: [] }>()
const { t } = useI18n()
const markdown = ref<InstanceType<typeof MarkdownEditor>>()
const initialDescription = ref(props.initial)
const generation = ref(0)
const choosingNote = ref(false)
const pendingRead = ref<symbol>()
const location = activeDocument.location.value!
const notes = computed(
  () =>
    folderIndex.value.byPath
      .get(location.folder)
      ?.documents.map((doc) => doc.name)
      .filter((name) => name.endsWith('.md')) ?? [],
)

function read() {
  return markdown.value?.read() ?? initialDescription.value
}

defineExpose({ read })

function finishEditing(event: FocusEvent) {
  if (
    !(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)
  ) {
    emit('change', read())
    emit('blur')
  }
}

function setChoosingNote(open: boolean) {
  choosingNote.value = open
  pendingRead.value = undefined
}

onBeforeUnmount(() => {
  pendingRead.value = undefined
})

async function insertNote(name: string) {
  if (pendingRead.value) {
    return
  }

  const request = Symbol()

  pendingRead.value = request

  try {
    const text = await api(location.profile, {
      op: 'read',
      folder: location.folder,
      name,
    })

    if (pendingRead.value !== request) {
      return
    }

    if (text) {
      const previous = read()

      initialDescription.value = previous ? previous + '\n\n' + text : text
      generation.value++
      emit('change', initialDescription.value)
      emit('blur')
    }

    setChoosingNote(false)
  } catch (error) {
    if (pendingRead.value === request) {
      pendingRead.value = undefined
      report(error)
    }
  }
}
</script>

<template>
  <header class="task-section-heading">
    <slot />
    <Dialog :open="choosingNote" @update:open="setChoosingNote">
      <DialogTrigger as-child>
        <Button type="button" size="sm" variant="ghost">
          <FileInput />
          {{ t('todo.insertNote') }}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{{ t('todo.insertNote') }}</DialogTitle>
          <DialogDescription>
            {{ t('todo.copyFrom', { folder: location.folder }) }}
          </DialogDescription>
        </DialogHeader>
        <div class="task-choices">
          <Button
            v-for="note in notes"
            :key="note"
            variant="ghost"
            :disabled="!!pendingRead"
            @click="insertNote(note)"
          >
            <FileInput />
            {{ note }}
          </Button>
          <p v-if="!notes.length" class="task-empty">{{ t('todo.noNotes') }}</p>
        </div>
      </DialogContent>
    </Dialog>
  </header>
  <div class="task-markdown" @focusout="finishEditing">
    <MarkdownEditor
      :key="generation"
      ref="markdown"
      :initial="initialDescription"
      @change="emit('change', $event)"
      @error="report"
    />
  </div>
</template>
