<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter, type RouteLocationRaw } from 'vue-router'
import {
  Search,
  Columns2,
  ArrowRight,
  FilePlus2,
  Settings2,
  Folder,
  CalendarDays,
  Contact,
  BookOpen,
  SquareCheck,
  PenLine,
  Timer,
  Trash2,
  Inbox,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import {
  api,
  writeDraft,
  system,
  documentKinds,
  extension,
  type Hit,
  type Source,
} from '@/api'
import { folderRoute, personalRoute, documentRoute } from '@/navigation'
import { active } from '../profiles/session'
import { flushLocal } from '../editors/useDocument'
import { flushDraft } from '../tools/drafts'
import { tools } from '../tools/registry'
import { clocks, toggle } from '../tools/clocks'
import { documentIcons } from '../workspace/documentIcons'
import { catalog, detached, openBeside, mainCommand } from '../workspace/tabs'
import { loadFolders, folders } from '../workspace/folders'
import { report, errorText, dismissFeedback } from '@/ui/feedback'
import { index, preferences, quickNote, searchOpen } from './system'

const router = useRouter()
const route = useRoute()
const { t } = useI18n()
const profile = active.value!
const query = ref('')
const source = ref<Source | ''>('')
const folder = ref('')
const kind = ref('')
const hits = ref<Hit[]>([])
const selected = ref(0)
const list = ref<HTMLElement>()
const loading = ref(false)
const creating = ref(false)
const title = ref('')
const destination = ref('')
const saving = ref(false)
const command = computed(() => query.value.trim().startsWith('>'))
const term = computed(() =>
  query.value
    .trim()
    .slice(command.value ? 1 : 0)
    .trim(),
)
const matching = (text: string) => text.toLowerCase().includes(term.value.toLowerCase())
const sources = computed(() =>
  (['folder', 'document', 'task', 'diary', 'calendar', 'contacts'] as const).filter(
    (k) => k === 'folder' || k === 'document' || k === 'task' || preferences.value[k],
  ),
)
const types = computed(() =>
  Object.entries(documentKinds).map(([value, d]) => ({ value, label: t(d.label) })),
)
const order = computed(() => folders.value.map((f) => f.path).sort())
const personal = {
  diary: BookOpen,
  contacts: Contact,
  calendar: CalendarDays,
  task: SquareCheck,
  folder: Folder,
}

type Result = {
  title: string
  path: string
  icon: typeof Search
  snippet?: string
  action: () => unknown
  beside?: () => unknown
}

function go(to: RouteLocationRaw) {
  if (detached && router.resolve(to).name !== 'document') {
    return mainCommand('route', router.resolve(to).fullPath)
  }

  return router.push(to)
}

function create() {
  title.value = command.value
    ? ''
    : term.value.replace(/[<>:"/\\|?*\n]/g, ' ').slice(0, 100)
  destination.value =
    folder.value || String(route.params.folder || folders.value[0]?.path || '')
  creating.value = true
  searchOpen.value = true
}

async function save() {
  if (saving.value) {
    return
  }

  saving.value = true

  try {
    const path = destination.value.trim()

    if (!folders.value.length) {
      await api(profile, { op: 'createFolder', name: path })
      await loadFolders()
    }

    const name = title.value.trim().replace(/\.md$/, '') + '.md'

    await writeDraft(profile, path, name, command.value ? '' : term.value)
    await loadFolders()

    if (detached) {
      await mainCommand('refresh')
    }

    searchOpen.value = false
    await go(documentRoute(path, name))
  } catch (e) {
    report(e)
  } finally {
    saving.value = false
  }
}

function record(h: Hit): Result | undefined {
  const path = t('system.' + h.source) + ' · ' + h.path

  if (h.source === 'document' || h.source === 'task') {
    const d = catalog.value.get(h.uid)

    if (!d) {
      return
    }

    const q: Record<string, string> = h.card ? { card: String(h.card) } : {}

    if (h.page) {
      q.page = String(h.page)
    }

    return {
      title: h.page ? h.title + ' · ' + t('reader.page') + ' ' + h.page : h.title,
      path,
      snippet: h.snippet,
      icon: h.source === 'task' ? SquareCheck : documentIcons[extension(d.name)],
      action: () => go({ ...documentRoute(d.folder, d.name), query: q }),
      beside: () => openBeside(d.uid, q),
    }
  }

  const action = () => {
    switch (h.source) {
      case 'folder':
        return go(folderRoute(h.path))
      case 'diary':
        return go({ ...personalRoute('diary'), query: { date: h.uid } })
      case 'contacts':
        return go({ ...personalRoute('contacts'), query: { contact: h.uid } })
      case 'calendar':
        return go({
          ...personalRoute('calendar'),
          query: { date: h.date.slice(0, 10), event: h.uid },
        })
    }
  }

  return {
    title: h.title || h.date,
    icon: personal[h.source],
    path: path.replace(/ · $/, ''),
    snippet: h.snippet,
    action,
  }
}

const results = computed<Result[]>(() => {
  if (!term.value && !command.value) {
    return [...catalog.value.values()]
      .filter(
        (d) =>
          d.openedAt &&
          (!source.value || source.value === 'document') &&
          (!kind.value || extension(d.name) === kind.value) &&
          (!folder.value ||
            d.folder === folder.value ||
            d.folder.startsWith(folder.value + '/')),
      )
      .sort((a, b) => b.openedAt! - a.openedAt!)
      .slice(0, 20)
      .map((d) => ({
        icon: documentIcons[extension(d.name)],
        title: d.name,
        path: d.folder,
        action: () => go(documentRoute(d.folder, d.name)),
        beside: () => openBeside(d.uid),
      }))
  }

  const rows: Result[] = []

  if (!command.value) {
    for (const hit of hits.value) {
      const row = record(hit)

      if (row) {
        rows.push(row)
      }
    }

    if (source.value || folder.value || kind.value) {
      return rows
    }
  }

  const actions: Result[] = [
    {
      title: t('system.create'),
      icon: FilePlus2,
      path: t('system.commands'),
      action: create,
    },
    {
      title: t('system.quick'),
      icon: PenLine,
      path: t('system.commands'),
      action: () => (detached ? mainCommand('quick') : quickNote()),
    },
    {
      title: t('system.start'),
      icon: Timer,
      path: t('system.commands'),
      action: async () => {
        if (detached) {
          return mainCommand('timer')
        }

        if (clocks.countdown.started === null) {
          await toggle('countdown')
        }
      },
    },
    ...(['inbox', 'trash'] as const).map((name) => ({
      title: t('system.' + name),
      path: 'iNote',
      icon: name === 'inbox' ? Inbox : Trash2,
      action: () => go({ name, params: { profile } }),
    })),
  ]

  rows.push(...actions.filter((r) => matching(r.title)))

  for (const tool of tools) {
    if (matching(t(tool.label) + ' ' + tool.keywords)) {
      rows.push({
        title: t(tool.label),
        path: t('system.tool'),
        icon: tool.icon,
        action: () => go(personalRoute(tool.id)),
      })
    }
  }

  for (const [tab, key] of Object.entries({
    general: 'general',
    account: 'account',
    agents: 'mcp.title',
    sync: 'sync.title',
    data: 'data',
    theme: 'theme',
    language: 'language',
    fullscreen: 'fullscreen',
    uiAnimations: 'uiAnimations',
    uiSounds: 'uiSounds',
    autostart: 'autostart',
    appUpdates: 'appUpdates',
    autoCheckUpdates: 'autoCheckUpdates',
    license: 'license',
    remember: 'remember',
    archive: 'archive',
    importZip: 'importZip',
    exportZip: 'exportZip',
    shortcut: 'system.shortcut',
    days: 'system.days',
    personal: 'system.personal',
  })) {
    if (matching(t('settings') + ' ' + t(key))) {
      rows.push({
        title: t(key),
        path: t('settings'),
        icon: Settings2,
        action: () =>
          go({
            name: 'settings',
            query: {
              tab:
                tab === 'remember'
                  ? 'account'
                  : ['archive', 'importZip', 'exportZip'].includes(tab)
                    ? 'data'
                    : tab,
              profile,
              setting: key,
            },
          }),
      })
    }
  }

  return rows
})

function reset() {
  source.value = ''
  folder.value = ''
  kind.value = ''
}

let previous: HTMLElement | null = null
let saved: Promise<unknown> | undefined

watch(
  searchOpen,
  (open) => {
    if (open) {
      previous = document.activeElement as HTMLElement
      query.value = ''
      creating.value = false
      dismissFeedback()
      saved = Promise.all([flushLocal(), flushDraft()]).catch(report)
      reset()
    }
  },
  { flush: 'sync' },
)
watch([searchOpen, query, folder, source, kind], (_, __, cleanup) => {
  selected.value = 0
  hits.value = []
  loading.value = false

  if (!searchOpen.value || !term.value || command.value) {
    return
  }

  let cancelled = false

  loading.value = true
  const timer = setTimeout(async () => {
    try {
      await saved
      await index(profile)

      if (cancelled) {
        return
      }

      const data = await system(profile, 'search', {
        query: term.value,
        folder: folder.value,
        source: source.value,
        extension: kind.value,
      })

      if (!cancelled) {
        hits.value = data
      }
    } catch (e) {
      if (!cancelled) {
        report(e)
      }
    } finally {
      if (!cancelled) {
        loading.value = false
      }
    }
  }, 140)

  cleanup(() => {
    cancelled = true
    clearTimeout(timer)
  })
})

function step(n: number) {
  const count = results.value.length

  if (count) {
    selected.value = (selected.value + n + count) % count
    list.value?.children[selected.value]?.scrollIntoView({ block: 'nearest' })
  }
}

async function choose(item?: Result, beside = false) {
  if (!item) {
    return
  }

  if (item.action === create) {
    create()

    return
  }

  searchOpen.value = false
  await nextTick()

  try {
    await (beside && item.beside ? item.beside : item.action)()
  } catch (e) {
    report(e)
  }
}

function parts(s: string) {
  const i = s.toLowerCase().indexOf(term.value.toLowerCase())

  if (i < 0 || !term.value) {
    return [s]
  }

  return [
    s.slice(0, i),
    s.slice(i, i + term.value.length),
    s.slice(i + term.value.length),
  ]
}
</script>

<template>
  <Dialog v-model:open="searchOpen">
    <DialogContent
      data-ui-sounds
      :aria-describedby="undefined"
      class="max-h-[85vh] gap-3 overflow-hidden sm:max-w-[660px]"
      @close-auto-focus.prevent="previous?.focus()"
    >
      <DialogTitle class="sr-only">{{ t('system.search') }}</DialogTitle>
      <form v-if="creating" class="grid gap-3 pt-2" @submit.prevent="save">
        <h2 class="font-semibold">{{ t('system.create') }}</h2>
        <Input v-model="title" :placeholder="t('name')" autofocus />
        <AppSelect
          v-if="order.length"
          v-model="destination"
          :options="order"
          :aria-label="t('folders')"
        />
        <Input v-else v-model="destination" :placeholder="t('newFolder')" />
        <Button :disabled="saving || !title.trim() || !destination.trim()">
          {{ t('create') }}
        </Button>
      </form>
      <template v-else>
        <div class="flex items-center gap-3 pr-7">
          <Search class="size-5 text-muted-foreground" />
          <input
            v-model="query"
            autofocus
            :placeholder="t('system.hint')"
            :aria-label="t('system.search')"
            class="min-w-0 flex-1 bg-transparent py-1 outline-none"
            @keydown.down.prevent="step(1)"
            @keydown.up.prevent="step(-1)"
            @keydown.enter.prevent="choose(results[selected], $event.shiftKey)"
          />
        </div>
        <div v-if="!command" class="grid grid-cols-3 gap-2">
          <AppSelect
            v-model="source"
            :options="[
              { value: '', label: t('system.source') },
              ...sources.map((value) => ({ value, label: t('system.' + value) })),
            ]"
          />
          <AppSelect
            v-model="folder"
            :options="[
              { value: '', label: t('system.folders') },
              ...order.map((value) => ({ value, label: value })),
            ]"
          />
          <AppSelect
            v-model="kind"
            :options="[{ value: '', label: t('system.types') }, ...types]"
          />
        </div>
        <small class="text-muted-foreground" aria-live="polite">
          {{
            loading
              ? t('system.index')
              : command
                ? t('system.commands')
                : term
                  ? t('system.search')
                  : t('system.recent')
          }}
        </small>
        <div ref="list" class="max-h-[50vh] overflow-y-auto">
          <div
            v-for="(r, i) in results"
            :key="i"
            class="hit-row"
            :class="{ highlight: selected === i }"
            @mousemove="selected = i"
          >
            <button
              class="flex min-w-0 flex-1 items-center gap-3 text-left"
              @click="choose(r)"
            >
              <component :is="r.icon" class="size-4 shrink-0 text-muted-foreground" />
              <span class="grid min-w-0 gap-0.5">
                <span
                  v-for="(s, j) in [r.title, r.path, r.snippet].filter(Boolean)"
                  :key="j"
                  class="truncate"
                  :class="j ? 'text-xs text-muted-foreground' : 'text-sm font-medium'"
                >
                  <template v-for="(part, k) in parts(s!)" :key="k">
                    <mark v-if="k === 1">{{ part }}</mark>
                    <template v-else>{{ part }}</template>
                  </template>
                </span>
              </span>
            </button>
            <button
              v-if="r.beside"
              :title="t('system.next')"
              class="p-2"
              @click="choose(r, true)"
            >
              <Columns2 class="size-4" />
            </button>
            <ArrowRight v-else class="mr-2 size-4" />
          </div>
        </div>
        <div
          v-if="!loading && !results.length"
          class="grid justify-items-center gap-3 pb-3 text-sm text-muted-foreground"
        >
          {{ t('system.empty') }}
          <div class="flex gap-2">
            <Button v-if="source || kind || folder" variant="outline" @click="reset">
              {{ t('system.reset') }}
            </Button>
            <Button v-if="!detached" @click="create">{{ t('system.create') }}</Button>
          </div>
        </div>
      </template>
      <small v-if="errorText" class="text-destructive" role="alert">
        {{ errorText }}
      </small>
    </DialogContent>
  </Dialog>
</template>
