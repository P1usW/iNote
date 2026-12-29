import { computed, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { api, defaults, observedRevision, type Snapshot } from '@/api'
import { i18n } from '@/i18n'

export const externalGeneration = ref(0)
export const session = ref<Snapshot>({
  externalRevision: 0,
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
  if (active.value !== snapshot.active) {
    observedRevision.clear()

    if (snapshot.active) {
      observedRevision.set(snapshot.active, snapshot.externalRevision)
    }
  }

  session.value = snapshot
  i18n.global.locale.value = snapshot.settings.language
  document.documentElement.lang = snapshot.settings.language
  document.documentElement.classList.toggle('dark', snapshot.settings.theme === 'dark')
}

export async function restoreSession() {
  applySnapshot(await api(null, { op: 'bootstrap' }))

  if (session.value.settings.fullscreen && getCurrentWindow().label === 'main') {
    const main = getCurrentWindow()
    // Applying fullscreen to a minimized window can restore it during autostart.
    let restored = false
    const unlisten = await main.onResized(() => restoreFullscreen().catch(console.error))

    async function restoreFullscreen() {
      if (!(await main.isMinimized()) && !restored) {
        restored = true
        unlisten()
        await main.setFullscreen(session.value.settings.fullscreen)
      }
    }

    await restoreFullscreen()
  }
}
