<script setup lang="ts">
import { RouterView } from 'vue-router'
import { pendingRoute } from './router'
import { busy } from './ui/feedback'
import AppFeedback from './ui/AppFeedback.vue'
import StartupPage from './ui/StartupPage.vue'
import { useDesktopWindow } from './ui/useDesktopWindow'

useDesktopWindow()
</script>

<template>
  <div class="application" :inert="busy || !!pendingRoute">
    <RouterView v-slot="{ Component }">
      <component :is="Component" v-if="Component" />
      <StartupPage v-else />
    </RouterView>
  </div>
  <AppFeedback />
</template>
