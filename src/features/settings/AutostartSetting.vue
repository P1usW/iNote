<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { Switch } from '@/components/ui/switch'
import { report, run } from '@/ui/feedback'
import { playUiSound } from '@/ui/sounds'

const { t } = useI18n()
const desktop = isTauri()
const enabled = ref<boolean>()

onMounted(async () => {
  if (desktop) {
    try {
      enabled.value = await invoke<boolean>('autostart')
    } catch {
      report('autostart')
    }
  }
})

function change(value: boolean) {
  return run(async () => {
    try {
      enabled.value = await invoke<boolean>('autostart', { enabled: value })

      if (enabled.value !== value) {
        report('autostart')

        return
      }

      playUiSound(value ? 'toggleOn' : 'toggleOff')
    } catch {
      enabled.value = await invoke<boolean>('autostart').catch(() => enabled.value)
      report('autostart')
    }
  })
}
</script>

<template>
  <div v-if="desktop" class="setting-row">
    <div>
      <label for="autostart">{{ t('autostart') }}</label>
      <p id="autostart-hint">{{ t('autostartHint') }}</p>
    </div>
    <Switch
      id="autostart"
      aria-describedby="autostart-hint"
      :disabled="enabled === undefined"
      :model-value="enabled ?? false"
      @update:model-value="change"
    />
  </div>
</template>
