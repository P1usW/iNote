<script setup lang="ts">
import { BundleType, getBundleType } from '@tauri-apps/api/app'
import { isTauri } from '@tauri-apps/api/core'
import { relaunch } from '@tauri-apps/plugin-process'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import { notice, report, run } from '@/ui/feedback'

const { t } = useI18n()
const bundle = ref<BundleType>()
const supported = computed(
  () =>
    bundle.value === BundleType.Nsis ||
    bundle.value === BundleType.Deb ||
    bundle.value === BundleType.AppImage,
)
const update = shallowRef<Update | null>(null)
const status = ref<'checkingUpdate' | 'installingUpdate' | null>(null)
let disposed = false

onMounted(async () => {
  if (isTauri()) {
    // Unbundled development builds have no installer to update.
    bundle.value = await getBundleType().catch(() => undefined)
  }
})

onUnmounted(() => {
  disposed = true

  return update.value?.close().catch(report)
})

function checkOrInstall() {
  return run(async () => {
    try {
      if (update.value) {
        status.value = 'installingUpdate'
        await update.value.downloadAndInstall()

        if (bundle.value !== BundleType.Nsis) {
          await relaunch()
        }

        return
      }

      status.value = 'checkingUpdate'
      const available = await check({ timeout: 15000 })

      if (disposed) {
        await available?.close()
      } else if (available) {
        update.value = available
      } else {
        notice.value = t('upToDate')
      }
    } finally {
      status.value = null
    }
  })
}
</script>

<template>
  <div v-if="supported" class="setting-row">
    <span>{{ t('appUpdates') }}</span>
    <Button variant="outline" :disabled="!!status" @click="checkOrInstall">
      {{
        status
          ? t(status)
          : update
            ? t('installUpdate', { version: update.version })
            : t('checkUpdates')
      }}
    </Button>
  </div>
</template>
