<script setup lang="ts">
import { flushAll, shutdownDesks } from '../workspace/tabs'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useI18n } from 'vue-i18n'
import { api, type Settings } from '@/api'
import { active, applySnapshot, session, user } from '@/features/profiles/session'
import { loadFolders } from '@/features/workspace/folders'
import { notice, run } from '@/ui/feedback'
import { ask, usePageAction } from '@/ui/pageActions'
import { revealTheme } from '@/ui/motion'
import { playUiSound } from '@/ui/sounds'
import SettingsPanel from './SettingsPanel.vue'
import { confirmVoiceExit } from '../tools/recorder'

const { t } = useI18n()
const execute = usePageAction()

function update(settings: Settings, key: keyof Settings, origin?: DOMRect) {
  return run(async () => {
    const previous = session.value.settings.fullscreen

    if (previous !== settings.fullscreen) {
      await getCurrentWindow().setFullscreen(settings.fullscreen)
    }

    try {
      const snapshot = await api(active.value, { op: 'settings', settings })

      if (key === 'theme') {
        await revealTheme(origin, () => applySnapshot(snapshot))
      } else {
        applySnapshot(snapshot)
      }

      if (typeof settings[key] === 'boolean') {
        playUiSound(settings[key] ? 'toggleOn' : 'toggleOff')
      }
    } catch (e) {
      if (previous !== settings.fullscreen) {
        await getCurrentWindow().setFullscreen(previous)
      }

      throw e
    }
  })
}

function logout() {
  const leave = async () => {
    await shutdownDesks()
    applySnapshot(await api(active.value, { op: 'logout' }))
    await loadFolders()

    return { name: 'login' }
  }

  if (!confirmVoiceExit(leave)) {
    return execute(leave, true)
  }
}

function archive(op: 'importZip' | 'exportZip') {
  return run(async () => {
    await flushAll()

    if (await api(active.value, { op })) {
      await loadFolders()
      notice.value = t(op === 'importZip' ? 'importOk' : 'exportOk')
    }
  })
}

function clear() {
  ask({
    title: t('clear'),
    description: t('clearWarning', { name: user.value?.login }),
    confirm: t('remove'),
    danger: true,
    async submit() {
      await flushAll()
      await api(active.value, { op: 'clear' })
      await loadFolders()
    },
  })
}
</script>

<template>
  <div class="min-h-0 flex-1 overflow-y-auto [scrollbar-gutter:stable_both-edges]">
    <SettingsPanel
      :settings="session.settings"
      :login="user?.login"
      @update="update"
      @logout="logout"
      @clear="clear"
      @archive="archive"
    />
  </div>
</template>
