<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Trash2, Undo2, Folder } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { system, extension, type TrashItem } from '@/api'
import { ask } from '@/ui/pageActions'
import { run, report } from '@/ui/feedback'
import { active, externalGeneration } from '../profiles/session'
import { folders, loadFolders } from '../workspace/folders'
import { formatSize } from '../workspace/formatSize'
import { documentIcons } from '../workspace/documentIcons'
import { trashRevision } from './system'

const { t, locale } = useI18n()
const items = ref<TrashItem[]>([])
const selected = ref<string[]>([])
const restoring = ref(false)
const destination = ref('@original')
const conflict = ref('')
const picked = computed(() =>
  items.value.filter((row) => selected.value.includes(row.id)),
)
const options = computed(() => [
  { value: '@original', label: t('system.original') },
  ...(picked.value.some((d) => d.document)
    ? []
    : [{ value: '', label: t('system.root') }]),
  ...folders.value.map((f) => ({ value: '/' + f.path, label: f.path })),
])
const date = (n: number) =>
  new Date(n).toLocaleString(locale.value, { dateStyle: 'medium', timeStyle: 'short' })
const profile = active.value!

async function load() {
  const rows = await system(profile, 'trash')

  if (active.value === profile) {
    items.value = rows
    selected.value = selected.value.filter((id) => rows.some((r) => r.id === id))
  }
}

watch([trashRevision, externalGeneration], () => load().catch(report), {
  immediate: true,
})

function purge(rows: TrashItem[]) {
  const size = formatSize(
    rows.reduce((sum, r) => sum + r.size, 0),
    locale.value,
  )

  ask({
    title: t('system.purge'),
    description: t('system.confirm', { count: rows.length, size }),
    confirm: t('system.purge'),
    danger: true,
    async submit() {
      await system(profile, 'purgeTrash', { ids: rows.map((r) => r.id) })
      await load()
    },
  })
}

function show() {
  conflict.value = ''
  destination.value = '@original'
  restoring.value = true
}

function restore(rename = false) {
  return run(async () => {
    conflict.value = ''

    try {
      for (const row of picked.value) {
        try {
          await system(profile, 'restoreTrash', {
            id: row.id,
            rename,
            destination:
              destination.value === '@original' ? undefined : destination.value.slice(1),
          })
        } catch (e) {
          if (String(e) === 'alreadyExists') {
            conflict.value = row.path

            return
          }

          throw e
        }
      }

      restoring.value = false
    } finally {
      await Promise.all([load(), loadFolders()])
    }
  })
}
</script>

<template>
  <section class="system-page">
    <header>
      <h1>{{ t('system.trash') }}</h1>
      <Button variant="outline" :disabled="!items.length" @click="purge(items)">
        <Trash2 />
        {{ t('system.emptyTrash') }}
      </Button>
    </header>
    <div v-if="items.length" class="system-bar">
      <label class="flex items-center gap-2">
        <input
          type="checkbox"
          :checked="items.length === selected.length"
          @change="
            selected = selected.length === items.length ? [] : items.map((r) => r.id)
          "
        />
        {{ t('system.selectAll') }}
      </label>
      <Button size="sm" :disabled="!picked.length" @click="show">
        <Undo2 />
        {{ t('system.restore') }}
      </Button>
      <Button
        size="sm"
        variant="outline"
        :disabled="!picked.length"
        @click="purge(picked)"
      >
        {{ t('system.purge') }}
      </Button>
    </div>
    <div v-else class="system-empty">
      <Trash2 />
      {{ t('system.noTrash') }}
    </div>
    <label v-for="row in items" :key="row.id" class="trash-row">
      <input v-model="selected" type="checkbox" :value="row.id" />
      <component
        :is="row.document ? documentIcons[extension(row.path)] : Folder"
        class="size-5"
      />
      <span class="min-w-0 flex-1 wrap-anywhere">
        {{ row.path }}
        <small>{{ t('system.removed') }} · {{ date(row.removed) }}</small>
      </span>
      <small>{{ formatSize(row.size, locale) }}</small>
      <span>
        {{ date(row.expires) }}
        <small>{{ t('system.expires') }}</small>
      </span>
    </label>
    <Dialog v-model:open="restoring">
      <DialogContent :aria-describedby="undefined" data-ui-sounds>
        <DialogTitle>{{ t('system.restore') }} · {{ picked.length }}</DialogTitle>
        <AppSelect
          v-model="destination"
          :options="options"
          :aria-label="t('system.destination')"
          @change="conflict = ''"
        />
        <p v-if="conflict" class="text-sm wrap-anywhere">
          {{ conflict }} · {{ t('system.conflict') }}
        </p>
        <div class="flex justify-end gap-2">
          <Button variant="outline" @click="restoring = false">{{ t('cancel') }}</Button>
          <Button @click="restore(!!conflict)">
            {{ t(conflict ? 'system.both' : 'system.restore') }}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  </section>
</template>
