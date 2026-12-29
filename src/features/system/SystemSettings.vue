<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Switch } from '@/components/ui/switch'
import { Button } from '@/components/ui/button'
import { active } from '../profiles/session'
import { run } from '@/ui/feedback'
import {
  shortcut,
  shortcutError,
  preferences,
  savePreferences,
  registerKey,
} from './system'

const { t } = useI18n()
const recording = ref(false)

function record(e: KeyboardEvent) {
  if (!recording.value) {
    return
  }

  e.stopPropagation()
  e.preventDefault()

  if (e.key === 'Escape') {
    recording.value = false

    return
  }

  if (
    !/^(Key[A-Z]|Digit[0-9]|F\d{1,2})$/.test(e.code) ||
    !(e.ctrlKey || e.metaKey || e.altKey)
  ) {
    return
  }

  recording.value = false
  const parts = [
    e.ctrlKey && 'Control',
    e.metaKey && 'Super',
    e.altKey && 'Alt',
    e.shiftKey && 'Shift',
    e.code.replace(/^Key/, ''),
  ].filter(Boolean)

  return registerKey(parts.join('+'))
}

function days(e: Event) {
  const input = e.target as HTMLInputElement

  if (!input.checkValidity() || !input.value) {
    input.value = String(preferences.value.days)

    return
  }

  return run(() => savePreferences({ ...preferences.value, days: input.valueAsNumber }))
}
</script>

<template>
  <div class="setting-row">
    <span>{{ t('system.shortcut') }}</span>
    <div class="flex gap-2">
      <Button
        variant="outline"
        @blur="recording = false"
        @click="recording = !recording"
        :data-recording="recording || undefined"
        @keydown="record"
      >
        {{ recording ? t('system.press') : shortcut || t('system.press') }}
      </Button>
      <Button v-if="shortcut" variant="ghost" @click="registerKey('')">
        {{ t('system.off') }}
      </Button>
    </div>
  </div>
  <p v-if="shortcutError" role="alert">{{ t('errors.shortcutUnavailable') }}</p>
  <template v-if="active">
    <label class="setting-row">
      {{ t('system.days') }}
      <input
        type="number"
        min="1"
        max="3650"
        class="w-24 rounded-md border p-2"
        :value="preferences.days"
        @change="days"
      />
    </label>
    <h3 class="mt-4 font-medium">{{ t('system.personal') }}</h3>
    <label
      v-for="k in ['diary', 'contacts', 'calendar'] as const"
      :key="k"
      class="setting-row"
    >
      {{ t('system.' + k) }}
      <Switch
        :model-value="preferences[k]"
        @update:model-value="
          (v) => run(() => savePreferences({ ...preferences, [k]: v }))
        "
      />
    </label>
  </template>
</template>
