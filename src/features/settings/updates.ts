import { flushAll } from '../workspace/tabs'
import { finishRecording } from '../tools/recorder'
import { BundleType, getBundleType, getVersion } from '@tauri-apps/api/app'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { relaunch } from '@tauri-apps/plugin-process'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { agents } from '@/api'
import { active, session } from '@/features/profiles/session'
import { report } from '@/ui/feedback'
import { version } from '../../../package.json'

const bundle = ref<BundleType>()
const update = shallowRef<Update | null>(null)

export const appVersion = ref(version)
export const availableVersion = computed(() => update.value?.version)
export const updateStatus = ref<'checkingUpdate' | 'installingUpdate' | null>(null)
export const supportsUpdates = computed(
  () =>
    bundle.value === BundleType.Nsis ||
    bundle.value === BundleType.App ||
    bundle.value === BundleType.Deb ||
    bundle.value === BundleType.AppImage,
)

export function useAppUpdates() {
  onMounted(async () => {
    if (isTauri()) {
      appVersion.value = await getVersion().catch(() => version)
      const type = await getBundleType().catch(() => undefined)

      if (type === BundleType.App) {
        const installed = await invoke<boolean>('is_installed_macos_app').catch(
          () => false,
        )

        if (!installed) {
          return
        }
      }

      bundle.value = type
    }
  })

  watch(
    () => supportsUpdates.value && session.value.settings.autoCheckUpdates,
    async (enabled) => {
      if (enabled) {
        await checkForUpdates(true)
      }
    },
  )

  onUnmounted(() => {
    bundle.value = undefined
    const pending = update.value

    update.value = null

    return pending?.close().catch(report)
  })
}

export async function checkForUpdates(background = false) {
  if (!supportsUpdates.value || updateStatus.value || update.value) {
    return
  }

  updateStatus.value = 'checkingUpdate'

  try {
    const available = await check({ timeout: 15000 })

    if (
      !supportsUpdates.value ||
      (background && !session.value.settings.autoCheckUpdates)
    ) {
      await available?.close()

      return
    }

    update.value = available
  } catch (error) {
    // Offline startup is silent. Manual checks report errors through the settings UI.
    if (!background) {
      throw error
    }
  } finally {
    updateStatus.value = null
  }
}

export async function installUpdate() {
  const available = update.value

  if (!available || updateStatus.value) {
    return
  }

  updateStatus.value = 'installingUpdate'

  try {
    await available.download()
    await finishRecording()
    await flushAll()
    await agents(active.value, { type: 'prepareUpdate' })
    await new Promise((resolve) => setTimeout(resolve, 3000))
    await available.install()

    if (bundle.value !== BundleType.Nsis) {
      await relaunch()
    }
  } finally {
    await agents(active.value, { type: 'cancelUpdate' }).catch(report)
    update.value = null
    updateStatus.value = null
    await available.close().catch(report)
  }
}
