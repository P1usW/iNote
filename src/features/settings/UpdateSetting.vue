<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'
import { notice, run } from '@/ui/feedback'
import {
  appVersion,
  availableVersion,
  checkForUpdates,
  installUpdate,
  supportsUpdates,
  updateStatus,
} from './updates'

const autoCheck = defineModel<boolean>('autoCheck', { required: true })
const { t } = useI18n()

function checkOrInstall() {
  return run(async () => {
    if (availableVersion.value) {
      return installUpdate()
    }

    await checkForUpdates()

    if (!availableVersion.value) {
      notice.value = t('upToDate')
    }
  })
}
</script>

<template>
  <div class="setting-row">
    <div>
      <span>{{ t('appUpdates') }}</span>
      <p>{{ t('appVersion', { version: appVersion }) }}</p>
    </div>
    <Button
      v-if="supportsUpdates"
      :data-sound="availableVersion ? 'installUpdate' : 'checkUpdate'"
      variant="outline"
      :disabled="!!updateStatus"
      @click="checkOrInstall"
    >
      <template v-if="updateStatus">{{ t(updateStatus) }}</template>
      <template v-else-if="availableVersion">
        {{ t('installUpdate', { version: availableVersion }) }}
      </template>
      <template v-else>{{ t('checkUpdates') }}</template>
    </Button>
  </div>
  <div class="setting-row">
    <div>
      <label for="auto-check-updates">{{ t('autoCheckUpdates') }}</label>
      <p v-if="!supportsUpdates">{{ t('packagedUpdatesOnly') }}</p>
    </div>
    <Switch id="auto-check-updates" v-model="autoCheck" />
  </div>
</template>
