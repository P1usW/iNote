<script setup lang="ts">
import { ref, watch, computed, defineAsyncComponent } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { useEventListener, useIntervalFn } from '@vueuse/core'
import { api, observedRevision, writeDraft } from '@/api'
import { active, applySnapshot, externalGeneration } from '@/features/profiles/session'
import { detached, reconcile } from './tabs'
import { diaryDraft } from '@/features/tools/drafts'
import { todayPrefs, initialPrefs } from '@/features/tools/personal'
import { busy, report, notice } from '@/ui/feedback'
import { homeRoute } from '@/navigation'
import { Button } from '@/components/ui/button'
import { folders, folderIndex, loadFolders } from './folders'
import { movingItem } from './useFileActions'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const changed = ref(false)
const dirty = ref(false)
const loading = ref(false)
const compare = ref(false)
const ConflictDiff = defineAsyncComponent(() => import('../tools/ConflictDiff.vue'))
const localEntry = ref('')
const savedEntry = ref('')
const personal = computed(() =>
  [
    'typing',
    'finance',
    'http',
    'contacts',
    'library',
    'timeTracking',
    'cards',
    'calendar',
    'diary',
    'today',
    'profile',
  ].includes(String(route.name)),
)

watch(
  () => route.path,
  () => {
    dirty.value = false
    changed.value = false
    compare.value = false
  },
)

useEventListener(
  window,
  'input',
  () => {
    if (personal.value && route.name !== 'diary') {
      dirty.value = true
    }
  },
  { capture: true },
)

function editing() {
  return (
    dirty.value ||
    diaryDraft?.().dirty ||
    document.querySelector('[role=dialog]') ||
    movingItem.value
  )
}

async function sync(force = false) {
  const profile = active.value

  if (!profile || busy.value || loading.value) {
    return
  }

  loading.value = true

  try {
    const revision = await api(profile, { op: 'revision' })

    if (active.value !== profile || observedRevision.get(profile) === revision) {
      return
    }

    if (!force && editing()) {
      changed.value = true

      return
    }

    const [snapshot, prefs] = await Promise.all([
      api(profile, { op: 'bootstrap' }),
      detached
        ? Promise.resolve([])
        : api<ReturnType<typeof initialPrefs>>(profile, {
            op: 'listRecords',
            kind: 'today_preferences',
          }),
      loadFolders(),
    ])

    if (
      active.value !== profile ||
      busy.value ||
      snapshot.externalRevision !== revision ||
      (!force && editing())
    ) {
      return
    }

    applySnapshot(snapshot)
    todayPrefs.value = prefs[0] ?? initialPrefs()
    observedRevision.set(profile, revision)
    changed.value = false
    dirty.value = false
    compare.value = false
    externalGeneration.value++

    await reconcile()

    if (
      route.name === 'folder' &&
      !folderIndex.value.byPath.has(String(route.params.folder))
    ) {
      await router.replace(homeRoute())
    } else if (route.name === 'home' && folders.value.length) {
      await router.replace(homeRoute())
    }
  } catch (e) {
    report(e)
  } finally {
    loading.value = false
  }
}

useIntervalFn(() => sync(), 2000)
useEventListener(window, 'focus', () => sync())

async function inspect() {
  const draft = diaryDraft?.()

  if (!draft || !active.value) {
    return
  }

  try {
    const entries = await api<{
      id: string
      body: string
      title: string
      mood: number
      comment?: string
      tags?: string[]
      photos?: { caption: string }[]
    }>(active.value, { op: 'listRecords', kind: 'diary_entries' })
    const latest = entries.find((e) => e.id === draft.id)

    localEntry.value = draft.text

    savedEntry.value = latest
      ? [
          latest.title,
          ['', '😞', '🙁', '😐', '🙂', '😄'][latest.mood],
          latest.comment,
          latest.tags?.map((k) => '#' + k).join(' '),
          ...(latest.photos ?? []).map((p) => p.caption),
          latest.body,
        ]
          .filter(Boolean)
          .join('\n\n')
      : t('errors.missingFile')
    compare.value = true
  } catch (e) {
    report(e)
  }
}

async function saveCopy() {
  const draft = diaryDraft?.()
  const profile = active.value

  if (!draft || !profile) {
    return
  }

  try {
    if (folders.value.length) {
      const name = draft.id + ' (' + t('copy') + ' ' + Date.now() + ').md'

      await writeDraft(profile, folders.value[0].path, name, draft.text)
      notice.value = folders.value[0].path + '/' + name
      await loadFolders()
    } else {
      await navigator.clipboard.writeText(draft.text)
      notice.value = t('mcp.copied')
    }
  } catch (e) {
    report(e)
  }
}
</script>

<template>
  <div
    v-if="changed"
    class="incoming"
    :data-quiet="route.name === 'diary' ? '' : undefined"
  >
    <span>{{ t('mcp.changes') }}</span>
    <template v-if="route.name === 'diary'">
      <Button
        size="sm"
        variant="outline"
        @click="compare ? (compare = false) : inspect()"
      >
        {{ t(compare ? 'kit.hide' : 'mcp.compare') }}
      </Button>
      <Button size="sm" variant="outline" @click="saveCopy">
        {{
          folders.length
            ? t('mcp.copyDiary') + ' · ' + folders[0].path
            : t('mcp.copyText')
        }}
      </Button>
    </template>
    <Button size="sm" variant="outline" :disabled="loading" @click="sync(true)">
      {{ t('mcp.reload') }}
    </Button>
    <ConflictDiff v-if="compare" :mine="localEntry" :theirs="savedEntry" />
  </div>
</template>

<style scoped>
.incoming {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  background: var(--muted);
  padding: 10px 20px;
  font-size: 13px;
}
.incoming span {
  flex: 1;
  min-width: 180px;
}
</style>
