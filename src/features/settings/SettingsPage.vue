<script setup lang="ts">
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useI18n } from 'vue-i18n'
import { api, type Settings } from '@/api'
import { active, applySnapshot, session, user } from '@/features/profiles/session'
import { loadFolders } from '@/features/workspace/folders'
import { notice, run } from '@/ui/feedback'
import { ask, usePageAction } from '@/ui/pageActions'
import { playUiSound } from '@/ui/sounds'
import SettingsPanel from './SettingsPanel.vue'

const { t } = useI18n()
const execute = usePageAction()

function update(settings: Settings, key: keyof Settings) {
  return run(async () => {
    const previous = session.value.settings.fullscreen

    if (previous !== settings.fullscreen) {
      await getCurrentWindow().setFullscreen(settings.fullscreen)
    }

    try {
      applySnapshot(await api(active.value, { op: 'settings', settings }))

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
  return execute(async () => {
    applySnapshot(await api(active.value, { op: 'logout' }))
    await loadFolders()

    return { name: 'login' }
  }, true)
}

function archive(op: 'importZip' | 'exportZip') {
  return run(async () => {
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
      await api(active.value, { op: 'clear' })
      await loadFolders()
    },
  })
}
</script>

<template>
  <SettingsPanel
    :settings="session.settings"
    :login="user?.login"
    @update="update"
    @logout="logout"
    @clear="clear"
    @archive="archive"
  />
</template>
