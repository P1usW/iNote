<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { api, batchRecords, type RecordChange } from '@/api'
import { active } from '../profiles/session'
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

type Photo = { id: string; caption: string }
type Entry = {
  id: string
  title: string
  mood: number
  body: string
  comment: string
  tags: string[]
  photos: Photo[]
}
const { t } = useI18n()
const profile = active.value!
const preferences = useRecords<{ id: string; memories: boolean }>('diary_preferences')
const showMemories = computed(() => preferences.rows.value[0]?.memories !== false)
const tag = ref('')
const filter = ref('')
const mood = ref(-1)
const from = ref('')
const to = ref('')
const photo = ref('')
const viewer = ref<HTMLDialogElement>()
const thumbnails = ref<Record<string, string>>({})
const originals = new Map<string, string>()
let uploading = Promise.resolve()
let version = 0
const { l, locale } = useKit()
const { rows, ready } = useRecords<Entry>('diary_entries')
const search = ref('')
const selected = ref(localDate())
const month = shallowRef(parseDate(selected.value))
const dates = computed(() => period(month.value, 'month').dates)
const entries = computed(() => new Map(rows.value.map((row) => [row.id, row])))
const tags = computed(() =>
  Array.from(new Set(rows.value.flatMap((r) => r.tags ?? []))).sort(),
)
const memories = computed(() =>
  rows.value
    .filter((r) => r.id < selected.value && r.id.slice(5) === selected.value.slice(5))
    .sort((a, b) => b.id.localeCompare(a.id)),
)
const periodRows = computed(() =>
  rows.value
    .filter(
      (e) =>
        (!from.value || e.id >= from.value) &&
        (!to.value || e.id <= to.value) &&
        (!filter.value || e.tags?.includes(filter.value)) &&
        [
          e.title,
          e.body,
          e.comment,
          ...(e.tags ?? []),
          ...(e.photos ?? []).map((p) => p.caption),
        ]
          .join(' ')
          .toLowerCase()
          .includes(search.value.toLowerCase()),
    )
    .sort((a, b) => b.id.localeCompare(a.id)),
)
const filtered = computed(() =>
  periodRows.value.filter((e) => mood.value === -1 || e.mood === mood.value),
)
const before = computed(() => filtered.value.find((e) => e.id < selected.value))
const after = computed(() => filtered.value.filter((e) => e.id > selected.value).at(-1))
const editor = ref<{ read(): string }>()
const blank = (id: string) => ({
  id,
  title: '',
  mood: 0,
  body: '',
  tags: [] as string[],
  comment: '',
  photos: [] as Photo[],
})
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
  entry.value = { ...blank(id), ...structuredClone(entries.value.get(id) ?? {}) }
  tag.value = ''
  originals.clear()
  thumbnails.value = {}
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
    if (
      typeof date === 'string' &&
      /^\d{4}-\d\d-\d\d$/.test(date) &&
      Number.isFinite(Date.parse(date)) &&
      new Date(date).toISOString().slice(0, 10) === date &&
      !date.startsWith('0000')
    ) {
      load(date)
    } else {
      load(selected.value)
    }
  }
})

function addTag() {
  const value = tag.value.trim().replace(/^#/, '')

  if (value && !entry.value.tags.includes(value)) {
    entry.value.tags.push(value)
    change()
  }

  tag.value = ''
}

watch(
  () => [
    ...entry.value.photos,
    ...(showMemories.value
      ? memories.value.flatMap((e) => e.photos?.slice(0, 1) ?? [])
      : []),
  ],
  (list) => {
    for (const p of list) {
      if (!thumbnails.value[p.id]) {
        api(profile, { op: 'diaryPhoto', id: p.id, thumb: true })
          .then((url) => {
            thumbnails.value[p.id] = url
          })
          .catch(report)
      }
    }
  },
)

async function show(id: string) {
  photo.value =
    originals.get(id) ?? (await api(profile, { op: 'diaryPhoto', id, thumb: false }))
  viewer.value?.showModal()
}

function upload(event: Event) {
  const field = event.target as HTMLInputElement
  const files = Array.from(field.files ?? [])

  field.value = ''
  uploading = uploading
    .then(async () => {
      for (const file of files) {
        if (
          !['image/png', 'image/jpeg', 'image/webp'].includes(file.type) ||
          file.size > 11 * 1024 * 1024
        ) {
          report(t('journalBad'))
          continue
        }

        const url = await new Promise<string>((resolve, reject) => {
          const reader = new FileReader()

          reader.onload = () => resolve(String(reader.result))
          reader.onerror = () => reject(reader.error)
          reader.readAsDataURL(file)
        })
        const img = new Image()

        img.src = url
        await img.decode()
        const canvas = document.createElement('canvas')
        const scale = Math.min(1, 280 / Math.max(img.width, img.height))

        canvas.width = Math.max(1, Math.round(img.width * scale))
        canvas.height = Math.max(1, Math.round(img.height * scale))
        canvas.getContext('2d')!.drawImage(img, 0, 0, canvas.width, canvas.height)
        const id = crypto.randomUUID()

        thumbnails.value[id] = canvas.toDataURL('image/jpeg', 0.8)
        originals.set(id, url)
        entry.value.photos.push({ id, caption: '' })
        change()
      }
    })
    .catch(() => report(t('journalBad')))
}

function movePhoto(i: number, step: number) {
  const photos = entry.value.photos

  photos.splice(i + step, 0, ...photos.splice(i, 1))
  change()
}

async function flush() {
  await uploading
  clearTimeout(timer)

  if (!ready.value) {
    return pending
  }

  const data: Entry = JSON.parse(
    JSON.stringify({ ...entry.value, body: editor.value?.read() ?? entry.value.body }),
  )
  const current = version

  pending = pending
    .catch(() => {})
    .then(async () => {
      const previous = entries.value.get(data.id)
      const empty =
        !data.body.trim() &&
        !data.title.trim() &&
        !data.mood &&
        !data.comment.trim() &&
        !data.tags.length &&
        !data.photos.length

      if (
        (empty && !previous) ||
        JSON.stringify({ ...blank(data.id), ...previous }) === JSON.stringify(data)
      ) {
        if (current === version) {
          status.value = 'saved'
        }

        return
      }

      const changes: RecordChange[] = [
        {
          kind: 'diary_entries',
          id: data.id,
          previous: previous ?? null,
          row: empty ? null : data,
        },
      ]

      for (const p of data.photos) {
        const url = originals.get(p.id)

        if (url) {
          changes.push({
            kind: 'diary_photos',
            id: p.id,
            previous: null,
            row: { id: p.id, parent: data.id, data: url, thumb: thumbnails.value[p.id] },
          })
        }
      }

      await batchRecords(profile, changes)

      for (const p of data.photos) {
        originals.delete(p.id)
      }

      rows.value = [
        ...(empty ? [] : [data]),
        ...rows.value.filter((r) => r.id !== data.id),
      ]

      if (current === version) {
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
  version++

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
    entry.value.comment,
    entry.value.tags.map((k) => '#' + k).join(' '),
    ...entry.value.photos.map((p) => p.caption),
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
      <label>
        <input
          type="checkbox"
          :checked="showMemories"
          @change="
            preferences.save({ id: 'prefs', memories: !showMemories }).catch(report)
          "
        />
        {{ t('journalMemory') }}
      </label>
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
                marked: filtered.some((e) => e.id === d.toString()),
                picked: d.toString() === selected,
              }"
              @click="open(d.toString())"
            >
              {{ d.day }}
            </button>
          </div>
        </div>
        <input type="search" v-model="search" :placeholder="l('search')" />
        <details class="panel">
          <summary class="cursor-pointer">{{ t('journalFilter') }}</summary>
          <div class="stack">
            <AppSelect
              v-model="filter"
              :options="[
                { value: '', label: t('journalTags') },
                ...tags.map((value) => ({ value, label: value })),
              ]"
            />
            <input type="date" v-model="from" :aria-label="t('sheet.from')" />
            <input type="date" v-model="to" :aria-label="t('sheet.to')" />
            <button
              @click="
                () => {
                  from = to = search = filter = ''
                  mood = -1
                }
              "
            >
              {{ t('journalAll') }}
            </button>
            <b>{{ t('journalDays') }} · {{ filtered.length }}</b>
            <div class="line">
              <button
                v-for="(label, n) in [t('journalNoMood'), ...moods]"
                :key="n"
                :aria-pressed="mood === n"
                @click="mood = mood === n ? -1 : n"
              >
                {{ label }} {{ periodRows.filter((e) => e.mood === n).length }}
              </button>
            </div>
          </div>
        </details>
        <datalist id="diary-tags">
          <option v-for="k in tags" :key="k" :value="k" />
        </datalist>
        <div class="stack max-h-64 overflow-auto">
          <button v-for="row in filtered" :key="row.id" @click="open(row.id)">
            {{ row.id }} {{ moods[row.mood - 1] }} {{ row.title?.slice(0, 32) }}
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
        <div class="line">
          <input
            class="grow"
            v-model="entry.comment"
            :placeholder="t('journalNote')"
            @input="change()"
          />
          <input
            list="diary-tags"
            v-model="tag"
            :placeholder="t('journalTags')"
            @keydown.enter.prevent="addTag"
          />
          <button @click="addTag" :disabled="!tag.trim()">+</button>
          <button
            v-for="(k, i) in entry.tags"
            :key="k"
            @click="
              () => {
                entry.tags.splice(i, 1)
                change()
              }
            "
          >
            #{{ k }} ×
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
        <div class="panel">
          <label>
            {{ t('journalPicture') }}
            <input
              type="file"
              accept="image/png,image/jpeg,image/webp"
              multiple
              @change="upload"
            />
          </label>
          <small>{{ t('journalSize') }}</small>
          <div class="fields">
            <div class="stack" v-for="(p, i) in entry.photos" :key="p.id">
              <button class="bare" @click="show(p.id).catch(report)">
                <img
                  class="h-36 w-full rounded-lg object-cover"
                  :src="thumbnails[p.id]"
                  :alt="p.caption"
                />
              </button>
              <input
                v-model="p.caption"
                @input="change()"
                :placeholder="t('journalCaption')"
              />
              <div class="line">
                <button :disabled="!i" @click="movePhoto(i, -1)">←</button>
                <button
                  :disabled="i === entry.photos.length - 1"
                  @click="movePhoto(i, 1)"
                >
                  →
                </button>
                <button
                  @click="
                    () => {
                      entry.photos.splice(i, 1)
                      change()
                    }
                  "
                >
                  {{ l('remove') }}
                </button>
              </div>
            </div>
          </div>
        </div>
        <section v-if="showMemories && memories.length" class="panel">
          <h2>{{ t('journalMemory') }}</h2>
          <button class="line" v-for="r in memories" :key="r.id" @click="open(r.id)">
            <img
              v-if="r.photos?.length"
              :src="thumbnails[r.photos[0].id]"
              alt=""
              class="size-14 rounded object-cover"
            />
            {{ r.id }} · {{ r.title }} {{ r.body.slice(0, 100) }}
          </button>
        </section>
        <dialog
          ref="viewer"
          class="m-auto max-h-[95vh] max-w-[95vw] rounded-xl bg-card text-foreground backdrop:bg-black/70"
          @click="viewer?.close()"
        >
          <img
            :src="photo || undefined"
            alt=""
            class="max-h-[90vh] max-w-[93vw] object-contain"
          />
        </dialog>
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
