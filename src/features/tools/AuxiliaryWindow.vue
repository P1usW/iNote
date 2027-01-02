<script setup lang="ts">
import { shallowRef, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useI18n } from 'vue-i18n'
import type { Tournament } from './tournament'
import TournamentBoard from './TournamentBoard.vue'

type View = {
  item?: Tournament
  settings?: { theme: string; language: 'ru' | 'en' }
  image?: string
  view: number
  focus?: string
}
const current = getCurrentWindow()
const data = shallowRef<View>()
const { locale } = useI18n()

function show(value: View) {
  data.value = value

  if (value?.settings) {
    locale.value = value.settings.language
    document.documentElement.classList.toggle('dark', value.settings.theme === 'dark')
  }
}

onMounted(async () => {
  await current.listen<View>('aux-data', (e) => show(e.payload))
  const first = await invoke<View>('aux_ready')

  if (!data.value) {
    show(first)
  }

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      current.close().catch(console.error)
    }
  })
})
</script>

<template>
  <img
    v-if="data?.image"
    :src="data.image"
    class="size-full object-contain"
    draggable="false"
    alt=""
  />
  <main v-else-if="data?.item" class="h-screen overflow-auto p-10 text-xl">
    <h1 class="text-4xl mb-8">{{ data.item.name }}</h1>
    <TournamentBoard :item="data.item" :view="data.view" :focus="data.focus" />
  </main>
</template>
