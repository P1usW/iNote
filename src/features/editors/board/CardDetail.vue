<script setup lang="ts">
import { useRouter } from 'vue-router'
import { ownDocument } from '../useDocument'
import { mainCommand, detached } from '@/features/workspace/tabs'
import { personalRoute } from '@/navigation'
import { report } from '@/ui/feedback'
import { vTabMotion } from '@/ui/motion'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, History, MessageSquare, SlidersHorizontal } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import CardDescriptionEditor from './CardDescriptionEditor.vue'
import CardLinks from './CardLinks.vue'
import TaskFields from '../studio/TaskFields.vue'
import { words as w } from '@/i18n'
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
const descriptionEditor = ref<InstanceType<typeof CardDescriptionEditor>>()
const doc = ownDocument()
const router = useRouter()

async function track() {
  await doc.flush()
  const route = {
    ...personalRoute('timeTracking'),
    query: { task: doc.uid.value + ':' + props.card.number },
  }

  if (detached) {
    await mainCommand('route', router.resolve(route).fullPath)
  } else {
    await router.push(route)
  }
}

const comment = ref('')
const task = computed(() => props.card)
const all = computed(() => Array.from(props.model.byNumber.value.values(), (x) => x.card))
const child = ref('')

function addChild() {
  if (!child.value.trim()) {
    return
  }

  const { model, card, column } = props
  const n = model.board.nextNumber

  model.addCard(column, {
    title: child.value.trim(),
    description: '',
    kind: 'task',
    priority: card.priority,
  })
  model.byNumber.value.get(n)!.card.parent = card.number
  child.value = ''
}

const filter = ref('all')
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
  if (descriptionEditor.value) {
    updateDescription(descriptionEditor.value.read())
  }
}

defineExpose({ syncDescription })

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
          <Button size="sm" variant="outline" @click="track().catch(report)">
            {{ t('trackStart') }}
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
          <AppSelect
            class="task-select"
            :model-value="card.priority"
            :aria-label="t('todo.priority')"
            @change="model.setPriority(card, $event as Card['priority'])"
            :options="priorities.map((value) => ({ value, label: t('todo.' + value) }))"
          />
        </label>
        <label>
          {{ t('todo.type') }}
          <AppSelect
            class="task-select"
            :model-value="card.kind"
            :aria-label="t('todo.type')"
            @change="model.setType(card, $event as Card['kind'])"
            :options="taskTypes.map((value) => ({ value, label: t('todo.' + value) }))"
          />
        </label>
        <label>
          {{ t('todo.location') }}
          <AppSelect
            class="task-select"
            :model-value="column?.id ?? ''"
            :aria-label="t('todo.location')"
            @change="changeLocation($event)"
            :options="[
              { value: '', label: t('todo.backlog') },
              ...model.board.columns.map((c) => ({ value: c.id, label: c.name })),
            ]"
          />
        </label>
        <TaskFields :task="card" :tasks="all" />
        <label
          v-for="tag in model.board.tags"
          :key="tag.id"
          :style="{ color: tag.color, display: 'flex' }"
        >
          <input v-model="task.tags" type="checkbox" :value="tag.id" />
          {{ tag.name }}
        </label>
      </aside>
      <div class="task-body">
        <section class="task-section">
          <CardDescriptionEditor
            ref="descriptionEditor"
            :initial="card.description"
            @change="updateDescription"
            @blur="editingDescription = false"
          >
            <h2>{{ t('todo.description') }}</h2>
          </CardDescriptionEditor>
        </section>
        <section class="task-section">
          <h2>{{ w.child }}</h2>
          <div
            v-for="item in all.filter((c) => c.parent === task.number)"
            :key="item.number"
          >
            <button @click="emit('open', item.number)">
              ↳ #{{ item.number }} {{ item.title }} · {{ item.progress ?? 0 }}%
            </button>
          </div>
          <form class="studio-bar" @submit.prevent="addChild">
            <input v-model="child" :placeholder="w.child" />
            <button>+ {{ w.add }}</button>
          </form>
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
          <ol v-tab-motion="filter" class="task-timeline">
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
  </article>
</template>
