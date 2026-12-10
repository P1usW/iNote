<script setup lang="ts">
import { computed } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  ArrowLeft,
  ChevronRight,
  Folder as FolderIcon,
  FolderOpen,
  Plus,
  Settings2,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import mark from '@/assets/mark.svg'
import { titleOf } from '@/api'
import { active, user } from '@/features/profiles/session'
import { folderRoute, homeRoute } from '@/navigation'
import { folders } from './folders'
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
    <aside class="sidebar">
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
          <button
            v-for="f in folders"
            :key="f.name"
            :class="{ current: selected === f.name }"
            @click="router.push(folderRoute(f.name))"
          >
            <component :is="selected === f.name ? FolderOpen : FolderIcon" />
            <span>{{ f.name }}</span>
            <small>{{ f.documents.length }}</small>
          </button>
        </nav>
      </template>
      <div class="side-bottom">
        <button :class="{ current: settingsPage }" @click="openSettings">
          <Settings2 />
          {{ t('settings') }}
        </button>
      </div>
    </aside>
    <main class="work">
      <header class="breadcrumbs">
        <Button
          v-if="settingsPage"
          size="icon-sm"
          variant="ghost"
          :aria-label="t('back')"
          @click="goToFolder"
        >
          <ArrowLeft />
        </Button>
        <span>{{ t('workspace') }}</span>
        <ChevronRight />
        <span v-if="settingsPage">{{ t('settings') }}</span>
        <template v-else>
          <button @click="goToFolder">{{ selected || t('folders') }}</button>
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
