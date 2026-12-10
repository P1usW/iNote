<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowLeft,
  FileInput,
  History,
  MessageSquare,
  SlidersHorizontal,
} from '@lucide/vue'
import { api } from '@/api'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { folders } from '@/features/workspace/folders'
import { report } from '@/ui/feedback'
import { activeDocument } from '../useDocument'
import MarkdownEditor from '../MarkdownEditor.vue'
import CardLinks from './CardLinks.vue'
import {
  priorities,
  taskTypes,
  type BoardModel,
  type Card,
  type Column,
  type Activity,
} from './boardModel'

const props = defineProps<{
  model: BoardModel
  card: Card
  column: Column | null
  backLabel: string
}>()
const emit = defineEmits<{ open: [number: number]; back: [] }>()
const { t, locale } = useI18n()
const markdown = ref<InstanceType<typeof MarkdownEditor>>()
const generation = ref(0)
const choosingNote = ref(false)
const reading = ref(false)
const comment = ref('')
const filter = ref('all')
const location = activeDocument.location.value!
const notes = computed(
  () =>
    folders.value
      .find((f) => f.name === location.folder)
      ?.documents.filter((name) => name.endsWith('.md')) ?? [],
)
const timeline = computed(() =>
  props.card.activity
    .filter(
      (entry) =>
        filter.value === 'all' ||
        (filter.value === 'comments') === (entry.kind === 'comment'),
    )
    .slice()
    .reverse(),
)
const dateFormat = computed(
  () =>
    new Intl.DateTimeFormat(locale.value, { dateStyle: 'medium', timeStyle: 'short' }),
)
let editingTitle = false
let editingDescription = false
let disposed = false

onBeforeUnmount(() => {
  disposed = true
})

function updateTitle(event: Event) {
  const input = event.target as HTMLInputElement

  if (input.value.trim() && input.value !== props.card.title) {
    props.model.setText(props.card, 'title', input.value, editingTitle)
    editingTitle = true
  }
}

function finishTitle(event: FocusEvent) {
  const input = event.target as HTMLInputElement

  input.value = input.value.trim() || props.card.title
  updateTitle(event)
  editingTitle = false
}

function updateDescription(value: string) {
  if (value !== props.card.description) {
    props.model.setText(props.card, 'description', value, editingDescription)
    editingDescription = true
  }
}

function syncDescription() {
  if (markdown.value) {
    updateDescription(markdown.value.read())
  }
}

defineExpose({ syncDescription })

function finishDescription(event: FocusEvent) {
  if (
    !(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)
  ) {
    syncDescription()
    editingDescription = false
  }
}

async function insertNote(name: string) {
  if (reading.value || !notes.value.includes(name)) {
    return
  }

  reading.value = true

  try {
    const text = await api(location.profile, {
      op: 'read',
      folder: location.folder,
      name,
    })

    if (disposed || !choosingNote.value) {
      return
    }

    syncDescription()
    const previous = props.card.description

    if (text) {
      updateDescription(previous ? previous + '\n\n' + text : text)
      generation.value++
    }

    choosingNote.value = false
    editingDescription = false
  } catch (error) {
    report(error)
  } finally {
    reading.value = false
  }
}

function postComment() {
  if (comment.value.trim()) {
    props.model.record(props.card, 'comment', comment.value.trim())
    comment.value = ''
  }
}

function historyText(entry: Activity) {
  const translated = entry.kind === 'priority' || entry.kind === 'type'

  return t('todo.events.' + entry.kind, {
    value: translated ? t('todo.' + entry.value) : entry.value,
  })
}

function changeLocation(id: string) {
  const destination = props.model.board.columns.find((item) => item.id === id) ?? null

  if (destination !== props.column) {
    props.model.move(props.card.number, destination)
  }
}
</script>

<template>
  <article class="task-detail">
    <div class="task-layout">
      <header class="task-main">
        <div class="task-nav">
          <Button size="sm" variant="ghost" @click="emit('back')">
            <ArrowLeft />
            {{ backLabel }}
          </Button>
          <span class="todo-number">#{{ card.number }}</span>
        </div>
        <h1 class="task-title">
          <input
            :value="card.title"
            :aria-label="t('todo.title')"
            @input="updateTitle"
            @blur="finishTitle"
            @keydown.enter="($event.target as HTMLInputElement).blur()"
          />
        </h1>
      </header>
      <aside class="task-properties">
        <h2>
          <SlidersHorizontal />
          {{ t('todo.properties') }}
        </h2>
        <label>
          {{ t('todo.priority') }}
          <select
            class="task-select"
            :value="card.priority"
            :aria-label="t('todo.priority')"
            @change="
              model.setPriority(
                card,
                ($event.target as HTMLSelectElement).value as Card['priority'],
              )
            "
          >
            <option v-for="priority in priorities" :key="priority" :value="priority">
              {{ t('todo.' + priority) }}
            </option>
          </select>
        </label>
        <label>
          {{ t('todo.type') }}
          <select
            class="task-select"
            :value="card.kind"
            :aria-label="t('todo.type')"
            @change="
              model.setType(
                card,
                ($event.target as HTMLSelectElement).value as Card['kind'],
              )
            "
          >
            <option v-for="kind in taskTypes" :key="kind" :value="kind">
              {{ t('todo.' + kind) }}
            </option>
          </select>
        </label>
        <label>
          {{ t('todo.location') }}
          <select
            class="task-select"
            :value="column?.id ?? ''"
            :aria-label="t('todo.location')"
            @change="changeLocation(($event.target as HTMLSelectElement).value)"
          >
            <option value="">{{ t('todo.backlog') }}</option>
            <option v-for="item in model.board.columns" :key="item.id" :value="item.id">
              {{ item.name }}
            </option>
          </select>
        </label>
      </aside>
      <div class="task-body">
        <section class="task-section">
          <header class="task-section-heading">
            <h2>{{ t('todo.description') }}</h2>
            <Button size="sm" variant="ghost" @click="choosingNote = true">
              <FileInput />
              {{ t('todo.insertNote') }}
            </Button>
          </header>
          <div class="task-markdown" @focusout="finishDescription">
            <MarkdownEditor
              :key="generation"
              ref="markdown"
              :initial="card.description"
              @change="updateDescription"
              @error="report"
            />
          </div>
        </section>
        <CardLinks :card="card" :model="model" @open="emit('open', $event)" />
        <section class="task-section">
          <header class="task-section-heading">
            <h2>
              <History />
              {{ t('todo.activity') }}
            </h2>
          </header>
          <Tabs v-model="filter">
            <TabsList :aria-label="t('todo.activity')">
              <TabsTrigger
                v-for="key in ['all', 'comments', 'history']"
                :key="key"
                :value="key"
              >
                {{ t('todo.' + key) }}
              </TabsTrigger>
            </TabsList>
          </Tabs>
          <form
            v-if="filter !== 'history'"
            class="task-comment"
            @submit.prevent="postComment"
          >
            <textarea
              v-model="comment"
              rows="2"
              :aria-label="t('todo.comment')"
              :placeholder="t('todo.comment')"
              @keydown.ctrl.enter.prevent="postComment"
            />
            <Button size="sm" type="submit" :disabled="!comment.trim()">
              <MessageSquare />
              {{ t('todo.post') }}
            </Button>
          </form>
          <ol class="task-timeline">
            <li v-for="(entry, index) in timeline" :key="index">
              <component :is="entry.kind === 'comment' ? MessageSquare : History" />
              <div>
                <header>
                  <strong>{{ entry.author }}</strong>
                  <time :datetime="new Date(entry.at).toISOString()">
                    {{ dateFormat.format(entry.at) }}
                  </time>
                </header>
                <p>{{ entry.kind === 'comment' ? entry.value : historyText(entry) }}</p>
              </div>
            </li>
          </ol>
        </section>
      </div>
    </div>
    <Dialog v-model:open="choosingNote">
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
            :disabled="reading"
            @click="insertNote(note)"
          >
            <FileInput />
            {{ note }}
          </Button>
          <p v-if="!notes.length" class="task-empty">{{ t('todo.noNotes') }}</p>
        </div>
      </DialogContent>
    </Dialog>
  </article>
</template>
