<script setup lang="ts">
import { computed, ref, shallowRef, watch, onBeforeUnmount } from 'vue'
import { parseDate } from '@internationalized/date'
import { useRoute } from 'vue-router'
import MarkdownEditor from '@/features/editors/MarkdownEditor.vue'
import { report, run } from '@/ui/feedback'
import { period } from './calendar/calendarModel'
import { registerDraft } from './drafts'
import { localDate } from './lifeModel'
import { useRecords } from './records'
import { useKit } from './kit'
import ToolPage from './ToolPage.vue'

type Entry = { id: string; title: string; mood: number; body: string }
const { l, locale } = useKit()
const { rows, ready, save, remove } = useRecords<Entry>('diary_entries')
const search = ref('')
const selected = ref(localDate())
const month = shallowRef(parseDate(selected.value))
const dates = computed(() => period(month.value, 'month').dates)
const entries = computed(() => new Map(rows.value.map((row) => [row.id, row])))
const filtered = computed(() =>
  rows.value
    .filter((e) =>
      (e.title + ' ' + e.body).toLowerCase().includes(search.value.toLowerCase()),
    )
    .sort((a, b) => b.id.localeCompare(a.id)),
)
const before = computed(() => filtered.value.find((e) => e.id < selected.value))
const after = computed(() => filtered.value.filter((e) => e.id > selected.value).at(-1))
const editor = ref<{ read(): string }>()
const blank = (id: string) => ({ id, title: '', mood: 0, body: '' })
const entry = ref<Entry>(blank(selected.value))
const status = ref('saved')
let pending = Promise.resolve()
let timer: ReturnType<typeof setTimeout>
const moods = ['😞', '🙁', '😐', '🙂', '😄']
const format = (date: string, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(locale.value, { ...options, timeZone: 'UTC' }).format(
    parseDate(date).toDate('UTC'),
  )

function load(id: string) {
  selected.value = id
  month.value = parseDate(id)
  entry.value = { ...(entries.value.get(id) || blank(id)) }
  status.value = 'saved'
}

const route = useRoute()
// A cached diary must not reload the date from its original URL on return from help.
const requestedDate = computed<string | undefined>((previous) => {
  if (route.name === 'markdownHelp') {
    return previous
  }

  return typeof route.query.date === 'string' ? route.query.date : undefined
})

watch([ready, requestedDate], ([ok, date]) => {
  if (ok) {
    if (typeof date === 'string' && entries.value.has(date)) {
      load(date)
    } else {
      load(selected.value)
    }
  }
})

function flush() {
  clearTimeout(timer)

  if (!ready.value) {
    return pending
  }

  const data = { ...entry.value, body: editor.value?.read() ?? entry.value.body }

  pending = pending
    .catch(() => {})
    .then(async () => {
      const previous = entries.value.get(data.id)

      if (!data.body.trim() && !data.title.trim() && !data.mood) {
        if (previous) {
          await remove(data.id)
        }
      } else if (
        !previous ||
        previous.body !== data.body ||
        previous.title !== data.title ||
        previous.mood !== data.mood
      ) {
        await save(data)
      }

      if (data.id === selected.value) {
        status.value = 'saved'
      }
    })
    .catch((e) => {
      status.value = 'retry'
      throw e
    })

  return pending
}

function change(body?: string) {
  if (body !== undefined) {
    entry.value.body = body
  }

  status.value = 'saving'
  clearTimeout(timer)
  timer = setTimeout(() => flush().catch(report), 550)
}

function open(id: string) {
  if (id === selected.value) {
    month.value = parseDate(id)

    return
  }

  return run(async () => {
    await flush()
    load(id)
  })
}

registerDraft(flush, () => ({
  id: entry.value.id,
  text: [
    entry.value.title,
    moods[entry.value.mood - 1] ?? '',
    editor.value?.read() ?? entry.value.body,
  ]
    .filter(Boolean)
    .join('\n\n'),
  dirty: status.value !== 'saved',
}))
onBeforeUnmount(() => clearTimeout(timer))

function setMood(n: number) {
  entry.value.mood = entry.value.mood === n ? 0 : n
  change()
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button @click="open(localDate())">{{ l('today') }}</button>
    </template>
    <div v-if="ready" class="columns diary-grid">
      <div class="stack">
        <div class="panel">
          <div class="line justify-between">
            <button
              :aria-label="l('previous')"
              @click="month = month.subtract({ months: 1 })"
            >
              ‹
            </button>
            <b>{{ format(month.toString(), { month: 'long', year: 'numeric' }) }}</b>
            <button :aria-label="l('next')" @click="month = month.add({ months: 1 })">
              ›
            </button>
          </div>
          <div class="days">
            <small v-for="d in dates.slice(0, 7)" :key="d.toString()">
              {{ format(d.toString(), { weekday: 'short' }) }}
            </small>
            <button
              class="bare"
              v-for="d in dates"
              :key="d.toString()"
              :class="{
                outside: d.month !== month.month,
                marked: entries.has(d.toString()),
                picked: d.toString() === selected,
              }"
              @click="open(d.toString())"
            >
              {{ d.day }}
            </button>
          </div>
        </div>
        <input type="search" v-model="search" :placeholder="l('search')" />
        <div class="stack max-h-64 overflow-auto">
          <button v-for="row in filtered" :key="row.id" @click="open(row.id)">
            {{ row.id }} {{ moods[row.mood - 1] }} {{ row.title.slice(0, 32) }}
          </button>
        </div>
      </div>
      <div class="stack">
        <div class="line">
          <button :disabled="!before" @click="before && open(before.id)">
            ‹ {{ l('previous') }}
          </button>
          <h2>{{ format(selected, { dateStyle: 'long' }) }}</h2>
          <button :disabled="!after" @click="after && open(after.id)">
            {{ l('next') }} ›
          </button>
          <button v-if="status === 'retry'" @click="flush().catch(report)">
            {{ l('retry') }}
          </button>
          <small v-else>{{ l(status) }}</small>
        </div>
        <div class="line">
          <small>{{ l('mood') }}</small>
          <button
            v-for="(m, i) in moods"
            :key="m"
            :aria-pressed="entry.mood === i + 1"
            @click="setMood(i + 1)"
          >
            {{ m }}
          </button>
        </div>
        <input :placeholder="l('title')" v-model="entry.title" @input="change()" />
        <div
          data-quiet
          class="flex flex-col border rounded-xl"
          style="height: max(360px, 52vh)"
        >
          <MarkdownEditor
            :key="selected"
            ref="editor"
            :initial="entry.body"
            @change="change"
            @error="report"
          />
        </div>
      </div>
    </div>
  </ToolPage>
</template>

<style scoped>
.diary-grid {
  grid-template-columns: 275px minmax(0, 1fr);
}
.days {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  text-align: center;
  gap: 2px;
}
.days button {
  height: 31px;
  border-radius: 8px;
}
.days button:hover {
  background: var(--muted);
}
.outside {
  opacity: 0.42;
}
.marked {
  box-shadow: inset 0 -3px #4fab89;
}
.days .picked {
  background: var(--primary);
  color: var(--primary-foreground);
}
@container (max-width:770px) {
  .diary-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
