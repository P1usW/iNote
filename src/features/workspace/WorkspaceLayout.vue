<script setup lang="ts">
import { detached, layout, focusTab, catalog, closed, reopen } from './tabs'
import { report } from '@/ui/feedback'
import { showSearch } from '../system/system'
import { Search, Inbox, Trash2, Undo2 } from '@lucide/vue'
import { useRetained } from '@/ui/useRetained'
import { computed, onMounted, ref, watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, ChevronRight, Download, Plus, Settings2 } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import mark from '@/assets/mark.svg'
import { animate, leaveGrid } from '@/ui/motion'
import { titleOf } from '@/api'
import ExternalChanges from './ExternalChanges.vue'
import { active, user, externalGeneration } from '@/features/profiles/session'
import ProfileAvatar from '@/features/profiles/ProfileAvatar.vue'
import { favoriteTools, tools } from '@/features/tools/registry'
import { availableVersion } from '@/features/settings/updates'
import { availableSnapshots } from '@/features/settings/sync'
import { homeRoute, personalRoute, folderRoute } from '@/navigation'
import { breadcrumbs } from './folderModel'
import FolderTree from './FolderTree.vue'
import MoveDialog from './MoveDialog.vue'
import { movingItem, useFileActions } from './useFileActions'

const platform = navigator.platform
const router = useRouter()
const { shown: displayItem, release } = useRetained(movingItem)

const route = useRoute()
const { t } = useI18n()
const { createFolder } = useFileActions()
const selected = computed(() => String(route.params.folder ?? ''))
const trail = computed(() => breadcrumbs(selected.value))
const trailBar = ref<HTMLElement>()
const favoriteBar = ref<HTMLElement>()

watch(
  favoriteTools,
  (next, previous) => {
    const nav = favoriteBar.value

    if (!nav || next.length === previous.length) {
      return
    }

    const added = next.find((item) => !previous.includes(item))

    if (added) {
      nav
        .querySelector('[data-favorite="' + added.id + '"]')
        ?.scrollIntoView({ block: 'nearest' })
    }

    animate(
      nav,
      [{ backgroundColor: 'var(--accent)' }, { backgroundColor: 'transparent' }],
      300,
    ).catch(console.warn)
  },
  { flush: 'post' },
)

function showCurrentPath() {
  const bar = trailBar.value

  if (bar) {
    bar.scrollLeft = bar.scrollWidth
  }
}

onMounted(showCurrentPath)
watch(() => route.path, showCurrentPath, { flush: 'post' })

watch(
  () => route.fullPath,
  () => {
    movingItem.value = undefined
  },
)

const settingsPage = computed(() => route.name === 'settings')
const markdownHelp = computed(() => route.name === 'markdownHelp')
// Keep the editor (selection, undo history and scroll position) only for a trip to help.
const pageKey = computed<string>((previous) => {
  if (markdownHelp.value) {
    return previous ?? route.path
  }

  if (route.name === 'document') {
    return 'document'
  }

  const personal = [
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
  ].includes(String(route.name))

  return route.path + (personal ? externalGeneration.value : '')
})
const currentTool = computed(() => tools.find((tool) => tool.id === route.name))
const profilePage = computed(() => route.name === 'profile')
const documentName = computed(() => String(route.params.name ?? ''))

function openSettings(tab?: 'sync') {
  const personal = currentTool.value?.id ?? (profilePage.value ? 'profile' : undefined)
  const query = personal
    ? { profile: active.value, personal }
    : selected.value
      ? { profile: active.value, folder: selected.value }
      : {}

  return router.push({ name: 'settings', query: { ...query, tab } })
}

function goToFolder() {
  if (active.value && route.query.profile === active.value) {
    const previousTool = tools.find((tool) => tool.id === route.query.personal)

    if (previousTool || route.query.personal === 'profile') {
      return router.push(personalRoute(previousTool?.id))
    }
  }

  const previous = route.query.profile === active.value ? route.query.folder : null

  return router.push(
    homeRoute(selected.value || (typeof previous === 'string' ? previous : undefined)),
  )
}
</script>

<template>
  <div class="shell" :style="detached ? { gridTemplateColumns: '1fr' } : undefined">
    <aside v-if="!detached" class="sidebar" data-ui-sounds>
      <div class="brand">
        <img :src="mark" alt="" />
        iNote
      </div>
      <button
        v-if="user"
        class="profile-chip"
        :title="user.login"
        :class="{ current: profilePage }"
        :aria-current="profilePage ? 'page' : undefined"
        data-sound="open"
        @click="router.push(personalRoute())"
      >
        <ProfileAvatar :profile="user" />
        <span>
          <strong>{{ user.login }}</strong>
          <small>{{ t('localProfile') }}</small>
        </span>
        <ChevronRight class="ml-auto size-4 shrink-0 text-muted-foreground" />
      </button>
      <template v-if="active">
        <nav class="system-nav">
          <button @click="showSearch()">
            <Search />
            {{ t('system.search') }}
            <kbd>{{ /Mac/.test(platform) ? '⌘K' : 'Ctrl K' }}</kbd>
          </button>
          <button
            v-for="name in ['inbox', 'trash'] as const"
            :key="name"
            :class="{ current: route.name === name }"
            @click="router.push({ name, params: { profile: active } })"
          >
            <component :is="name === 'inbox' ? Inbox : Trash2" />
            {{ t('system.' + name) }}
          </button>
        </nav>
        <Transition name="float">
          <nav
            ref="favoriteBar"
            v-if="favoriteTools.length"
            class="tool-nav"
            :aria-label="t('favorites')"
          >
            <div class="side-label">{{ t('favorites') }}</div>
            <TransitionGroup name="fav" appear @before-leave="leaveGrid">
              <button
                v-for="tool in favoriteTools"
                :data-favorite="tool.id"
                :key="tool.id"
                :class="{ current: currentTool?.id === tool.id }"
                :aria-current="currentTool?.id === tool.id ? 'page' : undefined"
                data-sound="open"
                @click="router.push(personalRoute(tool.id))"
              >
                <component :is="tool.icon" class="size-4" />
                {{ t(tool.label) }}
              </button>
            </TransitionGroup>
          </nav>
        </Transition>
        <div class="side-label">
          <span>{{ t('folders') }}</span>
          <Button
            size="icon-xs"
            variant="ghost"
            :aria-label="t('newFolder')"
            :title="t('newFolder')"
            @click="createFolder()"
          >
            <Plus />
          </Button>
        </div>
        <nav class="folder-nav" :aria-label="t('folders')">
          <FolderTree :key="active" :selected="selected" />
        </nav>
      </template>
      <div class="side-bottom">
        <button
          v-if="availableSnapshots && !settingsPage"
          data-sound="open"
          @click="openSettings('sync')"
        >
          <Download />
          {{ t('sync.newer', { count: availableSnapshots }) }}
        </button>
        <button
          v-if="availableVersion && !settingsPage"
          data-sound="updateAvailable"
          @click="openSettings()"
        >
          <Download />
          {{ t('updateAvailable', { version: availableVersion }) }}
        </button>
        <button
          :class="{ current: settingsPage }"
          data-sound="open"
          @click="openSettings()"
        >
          <Settings2 />
          {{ t('settings') }}
        </button>
      </div>
    </aside>
    <main class="work">
      <header ref="trailBar" class="breadcrumbs" data-ui-sounds>
        <Button
          v-if="settingsPage"
          size="icon-sm"
          variant="ghost"
          :aria-label="t('back')"
          data-sound="back"
          @click="goToFolder"
        >
          <ArrowLeft />
        </Button>
        <span>{{ t('workspace') }}</span>
        <ChevronRight />
        <span v-if="route.name === 'inbox' || route.name === 'trash'">
          {{ t('system.' + route.name) }}
        </span>
        <span v-else-if="settingsPage">{{ t('settings') }}</span>
        <span v-else-if="markdownHelp">{{ t('markdownHelp.title') }}</span>
        <span v-else-if="profilePage">{{ t('profile') }}</span>
        <template v-else-if="currentTool">
          <button data-sound="back" @click="router.push(personalRoute())">
            {{ t('profile') }}
          </button>
          <ChevronRight />
          <span>{{ t(currentTool.label) }}</span>
        </template>
        <template v-else>
          <span v-if="!trail.length">{{ t('folders') }}</span>
          <template v-for="(crumb, index) in trail" :key="crumb.path">
            <ChevronRight v-if="index" />
            <button
              :disabled="detached"
              data-sound="back"
              :title="crumb.path"
              @click="router.push(folderRoute(crumb.path))"
            >
              {{ crumb.name }}
            </button>
          </template>
          <template v-if="documentName">
            <ChevronRight />
            <span>{{ titleOf(documentName) }}</span>
          </template>
        </template>
      </header>
      <ExternalChanges />
      <nav
        v-if="
          active &&
          !markdownHelp &&
          route.name !== 'document' &&
          (layout.panes[0].tabs.length || closed.length)
        "
        class="background-tabs"
        data-quiet
      >
        <button
          v-for="tab in layout.panes.flatMap((p) => p.tabs)"
          :key="tab.uid"
          @click="focusTab(tab.uid).catch(report)"
        >
          {{ catalog.get(tab.uid)?.name }}
        </button>
        <button
          v-if="closed.length"
          :title="t('system.reopen')"
          @click="reopen().catch(report)"
        >
          <Undo2 />
        </button>
      </nav>
      <div :key="pageKey" class="route-page">
        <RouterView v-slot="{ Component }">
          <KeepAlive include="DocumentDesk,DiaryPage">
            <component :is="Component" />
          </KeepAlive>
        </RouterView>
      </div>
    </main>
    <MoveDialog
      v-if="displayItem"
      :item="displayItem"
      :open="!!movingItem"
      @closed="release"
    />
  </div>
</template>
