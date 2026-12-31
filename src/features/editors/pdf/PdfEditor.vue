<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  reactive,
  ref,
  shallowRef,
  watch,
} from 'vue'
import { useElementSize, useEventListener } from '@vueuse/core'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import {
  BookmarkPlus,
  ChevronLeft,
  ChevronRight,
  PanelLeft,
  ZoomIn,
  ZoomOut,
  Highlighter,
  Scan,
  Trash2,
  Pencil,
  Search,
  X,
} from '@lucide/vue'
import type { PDFDocumentProxy } from 'pdfjs-dist'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { ask } from '@/ui/pageActions'
import { report } from '@/ui/feedback'
import { documentRoute } from '@/navigation'
import { ownDocument } from '../useDocument'
import { id } from '../studio/studio'
import { loadPdf, outline, type Chapter } from './pdf'
import { positions, type Book, type Mark, type Selection, type Rect } from './model'
import PdfPage from './PdfPage.vue'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const { t } = useI18n()
const doc = ownDocument()
const router = useRouter()
const book: Book = JSON.parse(props.initial)
const { pages } = book
const count = pages.length
const widest = pages.reduce((w, p) => Math.max(w, p.width), 0)
const tallest = pages.reduce((h, p) => Math.max(h, p.height), 0)
const notes = reactive({ bookmarks: book.bookmarks, marks: book.marks })
const pdf = shallowRef<PDFDocumentProxy>()
const chapters = ref<Chapter[]>([])
const failed = ref(false)
const viewport = ref<HTMLElement>()
const { width, height } = useElementSize(viewport)
const sidebar = ref(false)
const section = ref('thumbnails')
const sections = ['thumbnails', 'outline', 'bookmarks', 'comments']
const mode = ref('continuous')
const fit = ref('width')
const zoom = ref(1)
const area = ref(false)
const selected = ref('')
const color = ref('#ffce30')
const selection = ref<Selection>()
const search = ref('')
const searching = ref(false)
const searchInput = ref<HTMLInputElement>()
const matches = computed(() => positions(pages, search.value))
const index = ref(0)
const match = computed(() => matches.value[index.value])
const hasText = pages.some((p) => p.text.trim())
const pageKey = 'pdf-page/' + doc.location.value!.profile + '/' + doc.uid.value
const clamp = (n: number) => Math.min(count, Math.max(1, Math.trunc(n) || 1))
const current = ref(
  clamp(
    Number(doc.query.value.page) ||
      Number(localStorage.getItem(pageKey)) ||
      book.lastPage,
  ),
)
const single = computed(() => mode.value === 'single')
const field = ref(String(current.value))
const pagesShown = computed(() =>
  single.value ? [current.value] : pages.map((_, i) => i + 1),
)
const marks = computed(() => {
  const groups = new Map<number, Mark[]>()

  for (const mark of notes.marks) {
    const group = groups.get(mark.page) ?? []

    group.push(mark)
    groups.set(mark.page, group)
  }

  return groups
})
const selectedMark = computed(() => notes.marks.find((m) => m.id === selected.value))
const scale = computed(() => {
  const page = pages[current.value - 1]
  const maxWidth = single.value ? page.width : widest
  const maxHeight = single.value ? page.height : tallest

  if (fit.value === 'width') {
    return Math.max(0.01, width.value / maxWidth)
  }

  if (fit.value === 'height') {
    return Math.max(0.01, height.value / maxHeight)
  }

  return zoom.value
})

// Cache the reading position locally so scrolling never rewrites the PDF.
watch(
  current,
  (n) => {
    field.value = String(n)
    localStorage.setItem(pageKey, String(n))
  },
  { immediate: true },
)
let content = props.initial
let source = ''

watch(
  notes,
  () => {
    // Keep the immutable binary and page index out of per-keystroke serialization.
    source ||= JSON.stringify({ version: book.version, data: book.data, pages }).slice(
      0,
      -1,
    )
    content =
      source + ',' + JSON.stringify({ ...notes, lastPage: current.value }).slice(1)
    emit('change', content)
  },
  { flush: 'sync' },
)
defineExpose({ read: () => content })

let task: ReturnType<typeof loadPdf> | undefined
let closed = false

onMounted(async () => {
  try {
    const raw = atob(book.data)
    const bytes = new Uint8Array(raw.length)

    for (let i = 0; i < raw.length; i++) {
      bytes[i] = raw.charCodeAt(i)
    }

    task = loadPdf(bytes)
    const file = await task.promise

    if (file.numPages !== count) {
      throw new Error('invalidDocument')
    }

    pdf.value = file
    await go(current.value)
    chapters.value = await outline(file).catch(() => [])
  } catch {
    failed.value = !closed
  }
})
onBeforeUnmount(() => {
  closed = true
  task?.destroy().catch(report)
})

function size(n: number, factor = scale.value) {
  const page = pages[n - 1]

  return { width: page.width * factor + 'px', height: page.height * factor + 'px' }
}

let targetScroll: number | undefined

async function go(n: number, rect?: Rect) {
  const page = clamp(n)

  current.value = page
  field.value = String(page)
  await nextTick()
  const view = viewport.value
  const el = view?.querySelector<HTMLElement>('[data-page="' + page + '"]')

  if (view && el && view.clientWidth) {
    view.scrollTop =
      el.offsetTop -
      12 +
      (rect ? Math.max(0, rect.y * el.offsetHeight - view.clientHeight / 3) : 0)

    // At low zoom the last pages cannot be aligned to the top of the viewport.
    targetScroll = view.scrollTop

    if (rect) {
      view.scrollLeft = el.offsetLeft + rect.x * el.offsetWidth - view.clientWidth / 3
    }
  }
}

function scrolled() {
  const view = viewport.value

  if (!view?.clientHeight || single.value) {
    return
  }

  if (view.scrollTop === targetScroll) {
    return
  }

  targetScroll = undefined

  if (view.scrollTop > 0 && view.scrollTop + view.clientHeight >= view.scrollHeight - 1) {
    current.value = count

    return
  }

  const children = view.children
  let i = current.value - 1
  const top = view.scrollTop + Math.min(view.clientHeight * 0.25, 100)

  while (i > 0 && (children[i] as HTMLElement)?.offsetTop > top) {
    i--
  }

  while (i + 1 < count && (children[i + 1] as HTMLElement)?.offsetTop <= top) {
    i++
  }

  current.value = i + 1
}

watch([scale, mode], () =>
  go(
    current.value,
    selectedMark.value?.page === current.value ? selectedMark.value.rects[0] : undefined,
  ),
)
// Consume search destinations once. A restored tab should use the current reading position.
watch(
  () => doc.query.value.page,
  async (n) => {
    if (!n) {
      return
    }

    search.value = ''
    searching.value = false
    await go(Number(n))
    const target = doc.location.value

    if (target && doc.focused.value && router.currentRoute.value.query.page === n) {
      await router.replace(documentRoute(target.folder, target.name)).catch(report)
    }
  },
  { immediate: true },
)

function toggleArea() {
  area.value = !area.value
  selection.value = undefined
}

function changeZoom(factor: number) {
  zoom.value = Math.max(0.1, Math.min(6, scale.value * factor))
  fit.value = 'custom'
}

function find(step: number) {
  const total = matches.value.length

  if (total) {
    index.value = (index.value + step + total) % total

    return go(match.value.page)
  }
}

watch(search, () => {
  index.value = 0

  return find(0)
})

async function showSearch() {
  searching.value = !searching.value

  if (!searching.value) {
    search.value = ''
  }

  await nextTick()
  searchInput.value?.focus()
}

useEventListener(window, 'keydown', (e) => {
  if (
    doc.focused.value &&
    (e.ctrlKey || e.metaKey) &&
    e.code === 'KeyF' &&
    !document.querySelector('[role=dialog]')
  ) {
    e.preventDefault()

    if (searching.value) {
      searchInput.value?.select()
    } else {
      return showSearch()
    }
  }
})

function bookmark(existing?: Book['bookmarks'][number]) {
  const page = existing?.page ?? current.value

  ask({
    title: t('reader.bookmarks'),
    editor: true,
    text: existing?.name ?? t('reader.page') + ' ' + page,
    confirm: t('kit.save'),
    async submit(name) {
      if (existing) {
        existing.name = name
      } else {
        notes.bookmarks.push({ name, page, id: id() })
      }

      sidebar.value = true
      section.value = 'bookmarks'
    },
  })
}

function focusMark(mark: Mark) {
  selected.value = mark.id

  return go(mark.page, mark.rects[0])
}

async function select(value?: Selection) {
  selected.value = ''
  selection.value = value

  if (area.value && value) {
    await annotate()
  }
}

async function annotate() {
  if (!selection.value) {
    return
  }

  const mark = { ...selection.value, id: id(), comment: '', color: color.value }

  notes.marks.unshift(mark)
  selection.value = undefined
  area.value = false
  window.getSelection()?.removeAllRanges()
  section.value = 'comments'
  sidebar.value = true
  await focusMark(mark)
  viewport.value?.parentElement
    ?.querySelector<HTMLTextAreaElement>('aside textarea')
    ?.focus()
}
</script>

<template>
  <div class="studio reader" data-quiet>
    <div class="bar">
      <button
        :title="t('reader.sidebar')"
        :aria-pressed="sidebar"
        @click="sidebar = !sidebar"
      >
        <PanelLeft />
      </button>
      <button
        :title="t('reader.previous')"
        :disabled="current <= 1"
        @click="go(current - 1)"
      >
        <ChevronLeft />
      </button>
      <input
        v-model="field"
        class="number"
        inputmode="numeric"
        :aria-label="t('reader.page')"
        @change="go(Number(field))"
        @keydown.enter="go(Number(field))"
      />
      <span>/ {{ count }}</span>
      <button
        :title="t('reader.next')"
        :disabled="current >= count"
        @click="go(current + 1)"
      >
        <ChevronRight />
      </button>
      <AppSelect
        v-model="mode"
        :aria-label="t('reader.mode')"
        :options="
          ['continuous', 'single'].map((value) => ({
            value,
            label: t('reader.' + value),
          }))
        "
      />
      <div class="group-row">
        <button :title="t('reader.out')" @click="changeZoom(0.8)"><ZoomOut /></button>
        <AppSelect
          v-model="fit"
          :aria-label="t('reader.zoom')"
          :options="[
            {
              value: 'custom',
              label: fit === 'custom' ? Math.round(scale * 100) + '%' : '100%',
            },
            { value: 'width', label: t('reader.width') },
            { value: 'height', label: t('reader.height') },
          ]"
          @change="
            (v) => {
              if (v === 'custom') {
                zoom = 1
              }
            }
          "
        />
        <button :title="t('reader.in')" @click="changeZoom(1.25)"><ZoomIn /></button>
      </div>
      <span class="spacer"></span>
      <div class="group-row">
        <button :title="t('reader.bookmark')" @click="bookmark()">
          <BookmarkPlus />
        </button>
        <input v-model="color" type="color" :aria-label="t('kit.color')" />
        <button
          :title="t('reader.highlight')"
          :disabled="!selection"
          @mousedown.prevent
          @click="annotate"
        >
          <Highlighter />
        </button>
        <button :title="t('reader.area')" :aria-pressed="area" @click="toggleArea">
          <Scan />
        </button>
        <button :title="t('kit.search')" :aria-pressed="searching" @click="showSearch">
          <Search />
        </button>
      </div>
    </div>
    <div v-if="searching" class="bar">
      <template v-if="hasText">
        <input
          ref="searchInput"
          v-model="search"
          type="search"
          :placeholder="t('kit.search')"
          @keydown.enter.prevent="find($event.shiftKey ? -1 : 1)"
          @keydown.esc="showSearch"
        />
        <small>{{ matches.length ? index + 1 : 0 }} / {{ matches.length }}</small>
        <button
          :title="t('reader.previous')"
          :disabled="!matches.length"
          @click="find(-1)"
        >
          <ChevronLeft />
        </button>
        <button :title="t('reader.next')" :disabled="!matches.length" @click="find(1)">
          <ChevronRight />
        </button>
      </template>
      <small v-else>{{ t('reader.noText') }}</small>
      <button :title="t('close')" @click="showSearch"><X /></button>
    </div>
    <p v-if="failed" role="alert">{{ t('errors.invalidDocument') }}</p>
    <div v-else-if="pdf" class="area">
      <aside v-if="sidebar" class="rail">
        <AppSelect
          v-model="section"
          :aria-label="t('reader.sidebar')"
          :options="sections.map((value) => ({ value, label: t('reader.' + value) }))"
        />
        <template v-if="section === 'thumbnails'">
          <button
            v-for="(_, i) in pages"
            :key="i"
            class="thumb"
            :aria-current="current === i + 1"
            @click="go(i + 1)"
          >
            <PdfPage
              :pdf="pdf"
              :page="i + 1"
              thumbnail
              :scale="104 / pages[i].width"
              :style="size(i + 1, 104 / pages[i].width)"
            />
            {{ i + 1 }}
          </button>
        </template>
        <template v-else-if="section === 'outline'">
          <small v-if="!chapters.length">{{ t('reader.noOutline') }}</small>
          <button
            v-for="(chapter, i) in chapters"
            :key="i"
            class="entry"
            :style="{ paddingLeft: 8 + chapter.depth * 10 + 'px' }"
            @click="go(chapter.page)"
          >
            {{ chapter.title }} · {{ chapter.page }}
          </button>
        </template>
        <template v-else-if="section === 'bookmarks'">
          <button @click="bookmark()">+ {{ t('reader.bookmark') }}</button>
          <div v-for="(b, i) in notes.bookmarks" :key="b.id" class="item">
            <button class="entry" @click="go(b.page)">{{ b.page }} · {{ b.name }}</button>
            <div class="group-row">
              <button :title="t('kit.edit')" @click="bookmark(b)"><Pencil /></button>
              <button :title="t('remove')" @click="notes.bookmarks.splice(i, 1)">
                <Trash2 />
              </button>
            </div>
          </div>
        </template>
        <template v-else>
          <small v-if="!notes.marks.length">{{ t('reader.hint') }}</small>
          <div v-for="(m, i) in notes.marks" :key="m.id" class="item">
            <button class="entry" :aria-current="selected === m.id" @click="focusMark(m)">
              {{ m.page }} · {{ m.text || t('reader.area') }}
            </button>
            <textarea
              v-model="m.comment"
              :placeholder="t('reader.comment')"
              @focus="focusMark(m)"
            ></textarea>
            <div class="group-row">
              <input v-model="m.color" type="color" :aria-label="t('kit.color')" />
              <button :title="t('remove')" @click="notes.marks.splice(i, 1)">
                <Trash2 />
              </button>
            </div>
          </div>
        </template>
      </aside>
      <div ref="viewport" class="viewport" @scroll.passive="scrolled">
        <PdfPage
          v-for="n in pagesShown"
          :key="n"
          :pdf="pdf"
          :page="n"
          :data-page="n"
          :scale="scale"
          :style="size(n)"
          :marks="marks.get(n)"
          :selected="selected"
          :area="area"
          :match="match?.page === n ? match : undefined"
          @select="select"
          @locate="go(n, $event)"
        />
      </div>
    </div>
    <p v-else>{{ t('reader.loading') }}</p>
  </div>
</template>

<style scoped>
.reader :deep(button svg) {
  width: 16px;
  height: 16px;
}
.reader .bar button {
  padding: 6px;
}
.reader .bar {
  gap: 4px;
}
.number {
  width: 55px;
  text-align: center;
}
.reader .rail {
  border-left: 0;
  border-right: 1px solid var(--border);
}
.rail > * {
  flex: none;
}
.viewport {
  padding: 12px;
  scrollbar-gutter: stable;
  overflow-anchor: none;
}
.viewport :deep(.paper) {
  margin: 0 auto 12px;
}
.thumb {
  display: grid;
  justify-items: center;
  gap: 6px;
  overflow: hidden;
}
.entry {
  text-align: left;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
.item {
  display: grid;
  gap: 5px;
  border-bottom: 1px solid var(--border);
  padding-bottom: 10px;
  grid-template-columns: minmax(0, 1fr);
}
button[aria-current='true'] {
  outline: 2px solid var(--primary);
}
.reader p {
  margin: auto;
  padding: 16px;
}
</style>
