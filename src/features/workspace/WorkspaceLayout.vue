<script setup lang="ts">
import { computed } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  ArrowLeft,
  ChevronRight,
  Download,
  Folder as FolderIcon,
  FolderOpen,
  Pin,
  Plus,
  Settings2,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import mark from '@/assets/mark.svg'
import { titleOf } from '@/api'
import { active, user } from '@/features/profiles/session'
import ProfileAvatar from '@/features/profiles/ProfileAvatar.vue'
import { favoriteTools, tools } from '@/features/tools/registry'
import { availableVersion } from '@/features/settings/updates'
import { homeRoute, personalRoute } from '@/navigation'
import { folders } from './folders'
import ItemRow from './ItemRow.vue'
import { useFileActions } from './useFileActions'

const router = useRouter()
const route = useRoute()
const { t } = useI18n()
const { createFolder } = useFileActions()
const selected = computed(() => String(route.params.folder ?? ''))
const settingsPage = computed(() => route.name === 'settings')
const currentTool = computed(() => tools.find((tool) => tool.id === route.name))
const profilePage = computed(() => route.name === 'profile')
const documentName = computed(() => String(route.params.name ?? ''))

function openSettings() {
  const personal = currentTool.value?.id ?? (profilePage.value ? 'profile' : undefined)
  const query = personal
    ? { profile: active.value, personal }
    : selected.value
      ? { profile: active.value, folder: selected.value }
      : {}

  return router.push({ name: 'settings', query })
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
  <div class="shell">
    <aside class="sidebar" data-ui-sounds>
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
        <nav v-if="favoriteTools.length" class="tool-nav" :aria-label="t('favorites')">
          <div class="side-label">{{ t('favorites') }}</div>
          <button
            v-for="tool in favoriteTools"
            :key="tool.id"
            :class="{ current: currentTool?.id === tool.id }"
            :aria-current="currentTool?.id === tool.id ? 'page' : undefined"
            data-sound="open"
            @click="router.push(personalRoute(tool.id))"
          >
            <component :is="tool.icon" class="size-4" />
            {{ t(tool.label) }}
          </button>
        </nav>
        <div class="side-label">
          <span>{{ t('folders') }}</span>
          <Button
            size="icon-xs"
            variant="ghost"
            :aria-label="t('newFolder')"
            :title="t('newFolder')"
            @click="createFolder"
          >
            <Plus />
          </Button>
        </div>
        <nav class="folder-nav">
          <ItemRow
            v-for="f in folders"
            :key="f.name"
            :item="{ folder: f.name }"
            :pinned="f.pinned"
            :current="selected === f.name"
          >
            <component :is="selected === f.name ? FolderOpen : FolderIcon" />
            <span>{{ f.name }}</span>
            <Pin
              v-if="f.pinned"
              class="folder-pin"
              role="img"
              :aria-label="t('pinned')"
            />
            <small>{{ f.documents.length }}</small>
          </ItemRow>
        </nav>
      </template>
      <div class="side-bottom">
        <button
          v-if="availableVersion && !settingsPage"
          data-sound="updateAvailable"
          @click="openSettings"
        >
          <Download />
          {{ t('updateAvailable', { version: availableVersion }) }}
        </button>
        <button
          :class="{ current: settingsPage }"
          data-sound="open"
          @click="openSettings"
        >
          <Settings2 />
          {{ t('settings') }}
        </button>
      </div>
    </aside>
    <main class="work">
      <header class="breadcrumbs" data-ui-sounds>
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
        <span v-if="settingsPage">{{ t('settings') }}</span>
        <span v-else-if="profilePage">{{ t('profile') }}</span>
        <template v-else-if="currentTool">
          <button data-sound="back" @click="router.push(personalRoute())">
            {{ t('profile') }}
          </button>
          <ChevronRight />
          <span>{{ t(currentTool.label) }}</span>
        </template>
        <template v-else>
          <button data-sound="back" @click="goToFolder">
            {{ selected || t('folders') }}
          </button>
          <template v-if="documentName">
            <ChevronRight />
            <span>{{ titleOf(documentName) }}</span>
          </template>
        </template>
      </header>
      <RouterView />
    </main>
  </div>
</template>
