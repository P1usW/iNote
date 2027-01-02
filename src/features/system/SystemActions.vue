<script setup lang="ts">
import { onMounted, watch, onBeforeUnmount } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { isTauri } from '@tauri-apps/api/core'
import { useRouter } from 'vue-router'
import { personalRoute } from '@/navigation'
import { nativeWindow } from '../workspace/tabs'
import { useEventListener, useIntervalFn } from '@vueuse/core'
import { system, type Preferences } from '@/api'
import { active, externalGeneration, session } from '../profiles/session'
import { folders } from '../workspace/folders'
import {
  detached,
  syncDesks,
  selected,
  closeTab,
  closed,
  reopen,
} from '../workspace/tabs'
import { busy, report, waitForAction } from '@/ui/feedback'
import {
  showSearch,
  searchOpen,
  quickNote,
  shortcut,
  registerKey,
  shortcutError,
  index,
  preferences,
  initialPreferences,
  pendingQuick,
  inboxRevision,
  trashRevision,
} from './system'
import SearchDialog from './SearchDialog.vue'
import './system.css'

const stops: UnlistenFn[] = []
const router = useRouter()

onMounted(async () => {
  if (detached || !isTauri()) {
    return
  }

  stops.push(
    await listen('quick-request', async () => {
      if (!active.value) {
        await router.push({ name: 'login' })
      }

      await quickNote().catch(report)
    }),
  )
  stops.push(
    await listen<string>('inbox-changed', ({ payload }) => {
      if (payload === active.value) {
        inboxRevision.value++
      }
    }),
  )
  stops.push(
    await listen('screen-request', async () => {
      if (active.value) {
        await nativeWindow('main', 'focus')
        await router.push(personalRoute('screenStudio'))
      }
    }),
  )
  await registerKey(shortcut.value)

  if (shortcutError.value) {
    await registerKey(shortcut.value, '')
  }
})
onBeforeUnmount(() => stops.forEach((stop) => stop()))

async function expire() {
  const p = active.value

  if (!p || detached) {
    return
  }

  await system(p, 'expireTrash')
  trashRevision.value++
}

useIntervalFn(() => expire().catch(report), 86400000)

watch(
  active,
  async (p) => {
    preferences.value = initialPreferences()
    searchOpen.value = false

    if (!p) {
      return
    }

    try {
      const prefs = (await system(p, 'localState', {
        key: 'preferences',
      })) as Preferences | null

      if (p !== active.value) {
        return
      }

      preferences.value = prefs ?? initialPreferences()

      if (detached) {
        return
      }

      if (pendingQuick.value) {
        await quickNote()
      }

      await expire()
      await index(p)
    } catch (e) {
      if (p === active.value) {
        report(e)
      }
    }
  },
  { immediate: true },
)

watch(
  [folders, externalGeneration, () => session.value.settings],
  async () => {
    if (!active.value || detached) {
      return
    }

    try {
      await waitForAction()
      await syncDesks()

      if (active.value) {
        await index(active.value)
      }
    } catch (e) {
      report(e)
    }
  },
  { flush: 'post' },
)

useEventListener(
  window,
  'keydown',
  (e) => {
    if (
      !active.value ||
      (e.target instanceof Element && !!e.target.closest('[data-recording]')) ||
      busy.value ||
      e.isComposing ||
      e.altKey ||
      !(e.ctrlKey || e.metaKey)
    ) {
      return
    }

    if (e.code === 'KeyK' && !e.shiftKey) {
      e.preventDefault()
      e.stopPropagation()

      if (!document.querySelector('[role=dialog]')) {
        showSearch()
      }
    } else if (!document.querySelector('[role=dialog],[role=listbox],[role=menu]')) {
      if (e.code === 'KeyT' && e.shiftKey && closed.value.length) {
        e.preventDefault()
        reopen().catch(report)
      }

      if (
        e.code === 'KeyW' &&
        !e.shiftKey &&
        selected.value &&
        location.hash.includes('/documents/')
      ) {
        e.preventDefault()
        closeTab(selected.value).catch(report)
      }
    }
  },
  { capture: true },
)
</script>

<template><SearchDialog v-if="active" :key="active" /></template>
