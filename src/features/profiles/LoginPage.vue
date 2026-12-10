<script setup lang="ts">
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { api, type Profile } from '@/api'
import { homeRoute } from '@/navigation'
import { loadFolders } from '@/features/workspace/folders'
import { ask, usePageAction } from '@/ui/pageActions'
import { applySnapshot, session } from './session'
import LoginPanel from './LoginPanel.vue'

const router = useRouter()
const { t } = useI18n()
const execute = usePageAction()

function login(login: string) {
  return execute(async () => {
    applySnapshot(await api(null, { op: 'login', login }))
    await loadFolders()

    return homeRoute()
  }, true)
}

function deleteProfile(p: Profile) {
  ask({
    title: t('deleteProfile'),
    description: t('profileWarning', { name: p.login }),
    confirm: t('remove'),
    danger: true,
    async submit() {
      applySnapshot(await api(null, { op: 'deleteProfile', id: p.id }))
    },
  })
}
</script>

<template>
  <LoginPanel
    :profiles="session.profiles"
    @login="login"
    @remove="deleteProfile"
    @settings="router.push({ name: 'settings' })"
  />
</template>
