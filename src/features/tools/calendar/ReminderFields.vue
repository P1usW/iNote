<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Bell, Plus, X } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { useI18n } from 'vue-i18n'
import type { Reminder } from '@/api'
import { reminderTime } from './reminderModel'
import { notificationPermission, notificationsOff } from './reminders'

const props = defineProps<{
  start: string
  allDay: boolean
  series?: string | null
  creating: boolean
}>()
const rules = defineModel<Reminder[]>({ required: true })
const step = defineModel<number>('step', { required: true })
const count = defineModel<number>('count', { required: true })
const entire = defineModel<boolean>('entire', { required: true })
const { t, locale } = useI18n()
const expanded = ref(rules.value.length > 0)
const preset = ref(0)

watch(
  () => props.allDay,
  (allDay) => {
    if (allDay) {
      for (const rule of rules.value) {
        if (!rule.at && !rule.time) {
          rule.time = '09:00'
        }
      }
    }
  },
)
const presets = computed(() => [
  { value: 0, label: t('kit.atStart') },
  ...[5, 15, 30, 60, 120, 1440].map((value) => ({
    value,
    label: t('kit.beforeStart', { n: value }),
  })),
  { value: -1, label: t('kit.customDelay') },
  { value: -2, label: t('kit.exactTime') },
])

function add() {
  rules.value.push({
    id: crypto.randomUUID(),
    done: false,
    minutes: preset.value < 0 ? 0 : preset.value,
    ...(preset.value === -2
      ? { at: props.start }
      : props.allDay
        ? { time: '09:00' }
        : {}),
  })

  return notificationPermission(true)
}

function preview(rule: Reminder) {
  const time = reminderTime(props.start, props.allDay, rule)

  return Number.isFinite(time)
    ? new Date(time).toLocaleString(locale.value, {
        dateStyle: 'medium',
        timeStyle: 'short',
      })
    : '—'
}

function changed(rule: Reminder) {
  rule.done = false
  delete rule.until
}
</script>

<template>
  <div v-if="creating" class="flex items-center gap-2">
    <AppSelect
      v-model="step"
      :aria-label="t('kit.recurrence')"
      :options="
        [0, 1, 7, 14].map((value) => ({ value, label: t('kit.repeatDays' + value) }))
      "
    />
    <label v-if="step" class="flex items-center gap-2">
      {{ t('kit.occurrences') }}
      <Input
        v-model.number="count"
        type="number"
        min="2"
        max="366"
        required
        class="w-20"
      />
    </label>
  </div>
  <Button
    type="button"
    variant="outline"
    size="sm"
    class="justify-self-start"
    :aria-expanded="expanded"
    @click="expanded = !expanded"
  >
    <Bell />
    {{ t('calendar.reminder') }} · {{ rules.length }}
  </Button>
  <div v-if="expanded" class="grid min-w-0 gap-3">
    <div class="flex gap-2">
      <AppSelect
        v-model="preset"
        :options="presets"
        :aria-label="t('calendar.reminder')"
      />
      <Button type="button" size="sm" :disabled="rules.length >= 32" @click="add">
        <Plus />
        {{ t('kit.add') }}
      </Button>
    </div>
    <div v-for="(rule, i) in rules" :key="rule.id" class="grid gap-1 border-t pt-2">
      <div class="flex flex-wrap items-center gap-2">
        <Input
          v-if="rule.at !== undefined"
          v-model="rule.at"
          type="datetime-local"
          required
          class="w-auto"
          :aria-label="t('kit.exactTime')"
          @input="changed(rule)"
        />
        <template v-else>
          <label class="flex items-center gap-2 text-sm">
            {{ t('kit.advanceMinutes') }}
            <Input
              v-model.number="rule.minutes"
              type="number"
              min="0"
              max="525600"
              required
              class="w-24"
              @input="changed(rule)"
            />
          </label>
          <Input
            v-if="allDay"
            v-model="rule.time"
            type="time"
            required
            class="w-auto"
            :aria-label="t('kit.time')"
            @input="changed(rule)"
          />
        </template>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          class="ml-auto"
          :aria-label="t('remove')"
          @click="rules.splice(i, 1)"
        >
          <X />
        </Button>
      </div>
      <small class="text-muted-foreground">
        {{ preview(rule) }} {{ rule.done ? '✓' : '' }}
      </small>
    </div>
    <label v-if="series" class="flex items-center gap-2 text-sm">
      <input v-model="entire" type="checkbox" />
      {{ t('kit.wholeSeries') }}
    </label>
    <p v-if="notificationsOff" class="text-sm text-muted-foreground">
      {{ t('kit.noNotifications') }}
    </p>
  </div>
</template>
