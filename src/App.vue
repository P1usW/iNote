<script setup lang="ts">
import './workspace.css'
import { detached } from './features/workspace/tabs'
import SystemActions from './features/system/SystemActions.vue'
import { RouterView } from 'vue-router'
import { pendingRoute } from './router'
import { useAppUpdates } from './features/settings/updates'
import { useVersionChecks } from './features/settings/sync'
import { busy } from './ui/feedback'
import AppFeedback from './ui/AppFeedback.vue'
import StartupPage from './ui/StartupPage.vue'
import { useDesktopWindow } from './ui/useDesktopWindow'
import { useMotion } from './ui/motion'
import { useUiSounds } from './ui/sounds'
import ClockWidget from './features/tools/ClockWidget.vue'
import PersonalWidgets from './features/tools/PersonalWidgets.vue'
import ReminderCenter from './features/tools/calendar/ReminderCenter.vue'

useMotion()
useDesktopWindow()

if (!detached) {
  useAppUpdates()
  useVersionChecks()
}

useUiSounds()
</script>

<template>
  <div
    class="application"
    :data-ui-sounds="$route.name === 'document' ? undefined : ''"
    :inert="busy || !!pendingRoute"
  >
    <RouterView v-slot="{ Component }">
      <component :is="Component" v-if="Component" />
      <StartupPage v-else />
    </RouterView>
    <template v-if="!detached">
      <ClockWidget />
      <PersonalWidgets />
      <ReminderCenter />
    </template>
    <SystemActions />
  </div>
  <AppFeedback />
</template>
