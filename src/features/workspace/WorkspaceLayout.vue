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
import { availableVersion } from '@/features/settings/updates'
import { homeRoute } from '@/navigation'
import { folders } from './folders'
import ItemRow from './ItemRow.vue'
import { useFileActions } from './useFileActions'

const router = useRouter()
const route = useRoute()
const { t } = useI18n()
const { createFolder } = useFileActions()
const selected = computed(() => String(route.params.folder ?? ''))
const settingsPage = computed(() => route.name === 'settings')
const documentName = computed(() => String(route.params.name ?? ''))

function openSettings() {
  const query = selected.value ? { profile: active.value, folder: selected.value } : {}

  return router.push({ name: 'settings', query })
}

function goToFolder() {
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
      <div v-if="user" class="profile-chip">
        <span class="avatar">{{ user.login.slice(0, 1).toUpperCase() }}</span>
        <div>
          <strong>{{ user.login }}</strong>
          <small>{{ t('local') }}</small>
        </div>
      </div>
      <template v-if="active">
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
