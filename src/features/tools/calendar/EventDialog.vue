<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { parseDate } from '@internationalized/date'
import { useI18n } from 'vue-i18n'
import { Check, Palette, Trash2 } from '@lucide/vue'
import RepeatFields from './RepeatFields.vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import ReminderFields from './ReminderFields.vue'
import { reminderRevision } from './reminders'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import { api, system, type EventInput } from '@/api'
import { busy, dismissFeedback, error, errorText, run } from '@/ui/feedback'
import { playUiSound } from '@/ui/sounds'
import { eventRange, lastDay, palette, textColor } from './calendarModel'

const props = defineProps<{
  open: boolean
  profile: string
  inboxId?: string
  event: EventInput & { id?: string }
}>()
const emit = defineEmits<{ closed: []; close: []; saved: [start?: string] }>()
const { t } = useI18n()
const { event } = props
const rules = ref((event.reminders ?? []).map((r) => ({ ...r })))
const recurrence = ref(event.recurrence)
const validRule = ref(true)
const scope = ref('one')
const entire = ref(false)
const title = ref(event.title)
const description = ref(event.description)
const startDate = ref(event.start.slice(0, 10))
const endDate = ref(event.allDay ? lastDay(event.end) : event.end.slice(0, 10))
const startTime = ref(event.allDay ? '09:00' : event.start.slice(11))
const endTime = ref(event.allDay ? '10:00' : event.end.slice(11))
const allDay = ref(event.allDay)
const color = ref(event.color)
const confirming = ref(false)
const range = computed(() =>
  eventRange(
    startDate.value,
    startTime.value,
    endDate.value,
    endTime.value,
    allDay.value,
  ),
)

watch(startDate, (date, previous) => {
  if (date && (endDate.value === previous || endDate.value < date)) {
    endDate.value = date
  }
})

function close() {
  if (busy.value) {
    return
  }

  dismissFeedback()

  if (confirming.value) {
    confirming.value = false
  } else {
    emit('close')
  }
}

function toggleAllDay(value: boolean) {
  if (endTime.value === '00:00' && endDate.value) {
    if (value && endDate.value > startDate.value) {
      endDate.value = lastDay(endDate.value)
    } else if (!value) {
      endDate.value = parseDate(endDate.value).add({ days: 1 }).toString()
    }
  }

  allDay.value = value
  playUiSound(value ? 'toggleOn' : 'toggleOff')
}

function save() {
  if (!range.value || !title.value.trim()) {
    return
  }

  const input = {
    ...range.value,
    title: title.value.trim(),
    description: description.value,
    color: color.value,
    allDay: allDay.value,
    reminders: rules.value,
    applyToSeries: scope.value === 'one' && entire.value,
    recurrence: recurrence.value,
    scope: scope.value,
  }

  return run(async () => {
    if (props.inboxId) {
      await system(props.profile, 'convertEvent', { id: props.inboxId, event: input })
    } else {
      await api(
        props.profile,
        event.id
          ? { op: 'updateCalendarEvent', id: event.id, event: input }
          : { op: 'createCalendarEvent', event: input },
      )
    }

    reminderRevision.value++
    emit('saved', input.start)
  })
}

function remove() {
  const id = event.id

  if (id) {
    return run(async () => {
      if (event.original || scope.value !== 'one') {
        await api(props.profile, { op: 'changeOccurrence', id, scope: scope.value })
      } else {
        await api(props.profile, { op: 'deleteCalendarEvent', id })
      }

      reminderRevision.value++
      emit('saved')
    })
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="close">
    <DialogContent
      @close-auto-focus="emit('closed')"
      data-ui-sounds
      :show-close-button="false"
      :aria-describedby="undefined"
      class="max-h-[calc(100vh-32px)] overflow-y-auto p-5 sm:max-w-[480px]"
    >
      <DialogTitle class="wrap-anywhere">
        {{
          confirming
            ? t('calendar.delete', { name: event.title })
            : t(event.id ? 'calendar.edit' : 'calendar.create')
        }}
      </DialogTitle>
      <form class="event-form" @submit.prevent="confirming ? remove() : save()">
        <template v-if="!confirming">
          <label>
            {{ t('name') }}
            <Input v-model="title" autofocus required />
          </label>
          <div class="flex items-center justify-between">
            <label for="all-day">{{ t('calendar.allDay') }}</label>
            <Switch
              id="all-day"
              :model-value="allDay"
              @update:model-value="toggleAllDay"
            />
          </div>
          <div class="event-dates" :class="{ full: allDay }">
            <label for="event-start">{{ t('calendar.start') }}</label>
            <Input id="event-start" v-model="startDate" type="date" required />
            <Input
              v-if="!allDay"
              v-model="startTime"
              type="time"
              required
              :aria-label="t('calendar.start')"
            />
            <label for="event-end">{{ t('calendar.end') }}</label>
            <Input id="event-end" v-model="endDate" type="date" required />
            <Input
              v-if="!allDay"
              v-model="endTime"
              type="time"
              required
              :aria-label="t('calendar.end')"
            />
          </div>
          <p v-if="!range" role="alert" class="form-error">
            {{ t('errors.invalidEventRange') }}
          </p>
          <label>
            {{ t('calendar.description') }}
            <textarea
              v-model="description"
              rows="3"
              class="border-input focus-visible:ring-ring/50 resize-y rounded-lg border px-2.5 py-2 font-normal outline-none focus-visible:ring-3"
            />
          </label>
          <div role="group" :aria-label="t('calendar.color')" class="color-picker">
            <span>{{ t('calendar.color') }}</span>
            <button
              v-for="value in palette"
              :key="value"
              type="button"
              :aria-label="value"
              :aria-pressed="color === value"
              :style="{ background: value, color: textColor(value) }"
              @click="color = value"
            >
              <Check v-if="color === value" class="size-4" />
            </button>
            <label
              :title="t('customColor')"
              :style="
                !palette.includes(color)
                  ? { background: color, color: textColor(color) }
                  : {}
              "
            >
              <Palette class="size-4" />
              <input v-model="color" type="color" :aria-label="t('customColor')" />
            </label>
          </div>
          <template v-if="event.series">
            <label>{{ t('recScope') }}</label>
            <AppSelect
              v-model="scope"
              :options="
                ['One', 'Future', 'All'].map((k) => ({
                  value: k.toLowerCase(),
                  label: t('rec' + k),
                }))
              "
            />
            <p
              v-if="scope !== 'one' && event.hasExceptions"
              class="text-sm text-destructive"
            >
              {{ t('recWarn') }}
            </p>
          </template>
          <RepeatFields
            v-if="!event.series || (event.original && scope !== 'one')"
            :existing="!!event.original"
            v-model="recurrence"
            v-model:valid="validRule"
            :profile="profile"
            :start="range?.start ?? ''"
          />
          <ReminderFields
            v-model="rules"
            v-model:entire="entire"
            :series="event.original || scope !== 'one' ? null : event.series"
            :start="range?.start ?? ''"
            :all-day="allDay"
          />
        </template>
        <p v-if="error" role="alert" class="form-error">{{ errorText }}</p>
        <div class="actions border-t pt-4">
          <Button
            v-if="event.id && !confirming"
            type="button"
            variant="ghost"
            class="text-destructive"
            :disabled="busy"
            @click="confirming = true"
          >
            <Trash2 />
            {{ t('remove') }}
          </Button>
          <span class="spacer" />
          <Button
            type="button"
            variant="outline"
            data-sound="close"
            :disabled="busy"
            @click="close"
          >
            {{ t('cancel') }}
          </Button>
          <Button
            v-if="confirming"
            type="submit"
            variant="destructive"
            data-sound="remove"
            :disabled="busy"
          >
            {{ t('remove') }}
          </Button>
          <Button
            v-else
            type="submit"
            data-sound="confirm"
            :disabled="
              busy ||
              !title.trim() ||
              !range ||
              (!validRule && (!event.original || scope !== 'one'))
            "
          >
            {{ t('apply') }}
          </Button>
        </div>
      </form>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.event-form,
.event-form > label {
  display: grid;
  gap: 14px;
  min-width: 0;
}
.event-form > label {
  gap: 6px;
}
@media (max-height: 580px) {
  .event-form {
    gap: 9px;
  }
  .event-form textarea {
    height: 54px;
  }
}
.event-dates {
  display: grid;
  grid-template-columns: 90px 1.35fr 1fr;
  align-items: center;
  gap: 8px;
}
.event-dates.full {
  grid-template-columns: 90px 1fr;
}
.color-picker {
  display: flex;
  align-items: center;
  gap: 8px;
}
.color-picker span {
  margin-right: auto;
}
.color-picker button,
.color-picker label {
  position: relative;
  display: grid;
  place-items: center;
  border: 1px solid var(--border);
  width: 26px;
  height: 26px;
  border-radius: 50%;
}
.color-picker [aria-pressed='true'],
.color-picker label:focus-within {
  outline: 1px solid var(--foreground);
  outline-offset: 2px;
}
.color-picker input {
  position: absolute;
  inset: 0;
  cursor: pointer;
  width: 100%;
  height: 100%;
  opacity: 0;
}
</style>
