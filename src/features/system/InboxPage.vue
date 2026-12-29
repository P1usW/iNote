<script setup lang="ts">
import { computed, ref, watch, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { Inbox, PenLine, ArrowRight } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { readDraft, system, type InboxNote, type DraftFile } from '@/api'
import { report, run, errorText } from '@/ui/feedback'
import { useRetained } from '@/ui/useRetained'
import { active, externalGeneration, user } from '../profiles/session'
import { folders, loadFolders } from '../workspace/folders'
import { catalog, flushAll } from '../workspace/tabs'
import { localDate } from '../tools/lifeModel'
import { newEvent } from '../tools/calendar/calendarModel'
import EventDialog from '../tools/calendar/EventDialog.vue'
import { useBoard } from '../editors/board/boardModel'
import { inboxRevision, quickNote } from './system'

const profile = active.value!
const { t, locale } = useI18n()
const notes = ref<InboxNote[]>([])
const note = ref<InboxNote>()
const { shown, release } = useRetained(note)
const event = shallowRef<ReturnType<typeof newEvent>>()
const { shown: shownEvent, release: releaseEvent } = useRetained(event)
const eventId = ref('')
const mode = ref('new')
const title = ref('')
const folder = ref('')
const target = ref('')
const column = ref('')
const due = ref('')
const draft = shallowRef<DraftFile>()
const file = computed(() => catalog.value.get(target.value))
const files = computed(() =>
  [...catalog.value.values()]
    .filter((d) => d.name.endsWith(mode.value === 'card' ? '.todo.json' : '.md'))
    .map((d) => ({ label: d.folder + ' / ' + d.name, value: d.uid })),
)
const columns = computed(() => {
  const cols: { id: string; name: string }[] =
    draft.value && mode.value === 'card' ? JSON.parse(draft.value.content).columns : []

  return [
    { value: '', label: t('system.backlog') },
    ...cols.map((c) => ({ value: c.id, label: c.name })),
  ]
})

async function refresh() {
  notes.value = await system(profile, 'inbox')
}

watch([inboxRevision, externalGeneration], () => refresh().catch(report), {
  immediate: true,
})
watch([mode, note], () => {
  target.value = mode.value === 'new' ? '' : (files.value[0]?.value ?? '')
})
watch([file, note], async ([d, n], _, cleanup) => {
  let stale = false

  cleanup(() => {
    stale = true
  })
  draft.value = undefined
  column.value = ''

  if (!d || !n) {
    return
  }

  try {
    await flushAll()
    const result = await readDraft(profile, d.folder, d.name)

    if (!stale && result.uid === d.uid) {
      draft.value = result
    }
  } catch (e) {
    report(e)
  }
})

function choose(n: InboxNote) {
  note.value = n
  title.value = n.text.trim().split('\n')[0].trim().slice(0, 120)
  folder.value = folders.value[0]?.path ?? ''
  mode.value = 'new'
  due.value = ''
}

function transfer() {
  const n = note.value!

  if (mode.value === 'event') {
    eventId.value = n.id
    event.value = {
      ...newEvent(localDate()),
      title: title.value.trim(),
      description: n.text,
    }
    note.value = undefined

    return
  }

  return run(async () => {
    await flushAll()

    if (mode.value === 'new') {
      const name = title.value.trim()

      await system(profile, 'convertNote', {
        id: n.id,
        name: name.endsWith('.md') ? name : name + '.md',
        folder: folder.value,
        content: n.text,
      })
    } else {
      const data = draft.value!
      const d = file.value!

      if (!data || data.uid !== d?.uid) {
        throw 'externalConflict'
      }

      let content = data.content + (data.content ? '\n\n' : '') + n.text

      if (mode.value === 'card') {
        const model = useBoard(data.content, user.value!.login)
        const dest = model.board.columns.find((c) => c.id === column.value) ?? null

        model.addCard(dest, {
          title: title.value.trim(),
          description: n.text,
          kind: 'task',
          priority: 'normal',
        })

        if (due.value) {
          ;(dest?.cards ?? model.board.backlog).at(-1)!.due = due.value
        }

        content = JSON.stringify(model.board)
      }

      await system(profile, 'convertNote', {
        id: n.id,
        name: d.name,
        folder: d.folder,
        content,
        version: data.version,
      })
    }

    note.value = undefined
    await Promise.all([refresh(), loadFolders()])
  })
}

function eventSaved() {
  event.value = undefined

  return refresh().catch(report)
}
</script>

<template>
  <section class="system-page">
    <header>
      <h1>{{ t('system.inbox') }}</h1>
      <Button @click="quickNote().catch(report)">
        <PenLine />
        {{ t('system.quick') }}
      </Button>
    </header>
    <div v-if="!notes.length" class="system-empty">
      <Inbox />
      {{ t('system.noNotes') }}
    </div>
    <article v-for="n in notes" :key="n.id" class="inbox-row">
      <small>{{ new Date(n.created).toLocaleString(locale) }}</small>
      <p class="whitespace-pre-wrap select-text wrap-anywhere">{{ n.text }}</p>
      <Button variant="outline" size="sm" @click="choose(n)">
        {{ t('system.move') }}
        <ArrowRight />
      </Button>
    </article>
    <Dialog
      :open="!!note"
      @update:open="
        (v) => {
          if (!v) {
            note = undefined
          }
        }
      "
    >
      <DialogContent
        v-if="shown"
        :aria-describedby="undefined"
        data-ui-sounds
        @close-auto-focus="release"
      >
        <DialogTitle>{{ t('system.destination') }}</DialogTitle>
        <p
          class="max-h-28 overflow-auto text-sm whitespace-pre-wrap wrap-anywhere text-muted-foreground"
        >
          {{ shown.text }}
        </p>
        <AppSelect
          v-model="mode"
          :options="
            ['new', 'append', 'card', 'event'].map((value) => ({
              value,
              label: t('system.' + value),
            }))
          "
        />
        <Input
          v-if="mode !== 'append'"
          v-model="title"
          :placeholder="t('system.title')"
        />
        <AppSelect
          v-if="mode === 'new' && folders.length"
          v-model="folder"
          :options="folders.map((f) => f.path)"
          :aria-label="t('folders')"
        />
        <template v-if="mode === 'append' || mode === 'card'">
          <AppSelect
            v-if="files.length"
            v-model="target"
            :options="files"
            :aria-label="t('system.destination')"
          />
          <template v-if="mode === 'card' && draft">
            <AppSelect
              v-model="column"
              :options="columns"
              :aria-label="t('system.column')"
            />
            <label>
              {{ t('system.due') }}
              <Input v-model="due" type="date" />
            </label>
          </template>
        </template>
        <small v-if="mode !== 'event' && (mode === 'new' ? !folder : !files.length)">
          {{ t('system.noDestination') }}
        </small>
        <p v-if="errorText" role="alert">{{ errorText }}</p>
        <Button
          :disabled="
            (mode !== 'append' && !title.trim()) ||
            (mode === 'new' ? !folder : mode !== 'event' && !draft)
          "
          @click="transfer"
        >
          {{ t('system.move') }}
        </Button>
      </DialogContent>
    </Dialog>
    <EventDialog
      v-if="shownEvent"
      :open="!!event"
      :event="shownEvent"
      :profile="profile"
      :inbox-id="eventId"
      @close="event = undefined"
      @closed="releaseEvent"
      @saved="eventSaved"
    />
  </section>
</template>
