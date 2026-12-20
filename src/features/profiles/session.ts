import { computed, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { api, defaults, type Snapshot } from '@/api'
import { i18n } from '@/i18n'

export const session = ref<Snapshot>({
  profiles: [],
  favoriteTools: [],
  toolOrder: [],
  active: null,
  settings: { ...defaults },
})
export const active = computed(() => session.value.active)
export const user = computed(() =>
  session.value.profiles.find((p) => p.id === active.value),
)

export function applySnapshot(snapshot: Snapshot) {
  session.value = snapshot
  i18n.global.locale.value = snapshot.settings.language
  document.documentElement.lang = snapshot.settings.language
  document.documentElement.classList.toggle('dark', snapshot.settings.theme === 'dark')
}

export async function restoreSession() {
  applySnapshot(await api(null, { op: 'bootstrap' }))
  await getCurrentWindow().setFullscreen(session.value.settings.fullscreen)
}
