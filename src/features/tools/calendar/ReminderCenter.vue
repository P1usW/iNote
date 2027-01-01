<script setup lang="ts">
import { computed, ref, shallowRef, watch, onMounted, onUnmounted } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { Bell, ChevronLeft, ChevronRight } from '@lucide/vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { onAction, registerActionTypes } from '@tauri-apps/plugin-notification'
import { active, externalGeneration } from '@/features/profiles/session'
import { api, type CalendarEvent } from '@/api'
import { personalRoute } from '@/navigation'
import { report } from '@/ui/feedback'
import { Button } from '@/components/ui/button'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { dueReminders } from './reminderModel'
import {
  reminderRevision,
  notificationPermission,
  notificationsOff,
  notifyReminder,
} from './reminders'

const { t, locale } = useI18n()
const router = useRouter()
const now = ref(Date.now())
let calendarDay = new Date().toDateString()

useIntervalFn(() => {
  const day = new Date().toDateString()

  if (day !== calendarDay) {
    calendarDay = day
    reminderRevision.value++
  }
}, 60000)
const scheduled = shallowRef<CalendarEvent[]>([])
const queue = computed(() => dueReminders(scheduled.value, Number.MAX_SAFE_INTEGER))
const due = computed(() => queue.value.filter((item) => item.time <= now.value))
const selected = ref('')
const first = computed(
  () => due.value.find((item) => item.key === selected.value) ?? due.value[0],
)
const position = computed(() => due.value.indexOf(first.value))

function move(step: number) {
  selected.value =
    due.value[(position.value + step + due.value.length) % due.value.length].key
}

const delay = ref(15)
const saving = ref(false)
const notified = new Set<string>()
let listener: Awaited<ReturnType<typeof onAction>> | undefined

watch(
  locale,
  async () => {
    try {
      await registerActionTypes([
        {
          id: 'reminder',
          actions: [
            { id: 'open', title: t('kit.openEvent') },
            { id: 'snooze', title: t('kit.snooze') + ' · 15 ' + t('kit.minUnit') },
            { id: 'dismiss', title: t('kit.dismissReminder') },
          ],
        },
      ])
    } catch (error) {
      console.warn(error)
    }
  },
  { immediate: true },
)

onMounted(async () => {
  try {
    listener = await onAction(({ actionId, notification }) => {
      const extra = notification?.extra
      const item = due.value.find((entry) => entry.key === extra?.key)

      if (!item || extra?.profile !== active.value) {
        return
      }

      const action = actionId === 'snooze' || actionId === 'dismiss' ? actionId : 'open'

      resolve(action, item, true).catch(report)
    })
  } catch (error) {
    console.warn(error)
  }
})
onUnmounted(() => listener?.unregister().catch(report))

useIntervalFn(() => {
  now.value = Date.now()
}, 1000)
watch(
  active,
  () => {
    scheduled.value = []
    selected.value = ''
    notified.clear()
    notificationsOff.value = false
  },
  { flush: 'sync' },
)

watch(
  [active, externalGeneration, reminderRevision],
  async ([profile], _, cleanup) => {
    let stale = false

    cleanup(() => {
      stale = true
    })

    if (!profile) {
      return
    }

    try {
      const rows = await api(profile, { op: 'listReminders' })

      if (!stale) {
        scheduled.value = rows

        if (rows.length) {
          await notificationPermission()
        }
      }
    } catch (error) {
      if (!stale) {
        report(error)
      }
    }
  },
  { immediate: true },
)

watch(
  () => due.value.map((item) => item.key).join(','),
  async () => {
    const profile = active.value
    const fresh = due.value.filter((item) => !notified.has(item.key))

    if (!fresh.length) {
      return
    }

    for (const item of fresh) {
      notified.add(item.key)
    }

    try {
      if (
        (await getCurrentWindow().isMinimized()) &&
        (await notificationPermission()) &&
        profile === active.value &&
        due.value.some((item) => item.key === fresh[0].key)
      ) {
        await notifyReminder({
          actionTypeId: 'reminder',
          extra: { profile, key: fresh[0].key },
          title: t('calendar.reminder') + (fresh.length > 1 ? ' × ' + fresh.length : ''),
          body: fresh[0].event.title + ' · ' + fresh[0].event.start.replace('T', ' '),
        })
      }
    } catch {
      notificationsOff.value = true
    }
  },
)

async function resolve(
  action: 'open' | 'dismiss' | 'snooze',
  item = first.value,
  desktop = false,
) {
  const profile = active.value

  if (!profile || saving.value || !item) {
    return
  }

  const { event, rule } = item

  saving.value = true

  try {
    if (action === 'open') {
      if (desktop) {
        const win = getCurrentWindow()

        await win.unminimize()
        await win.setFocus()
      }

      if (profile !== active.value) {
        return
      }

      const failure = await router.push({
        ...personalRoute('calendar'),
        query: { date: event.start.slice(0, 10), event: event.id, reminder: item.key },
      })

      if (failure) {
        return
      }
    }

    await api(profile, {
      op: 'resolveReminder',
      id: event.id,
      rule: rule.id,
      until:
        action === 'snooze'
          ? Date.now() + (desktop ? 15 : delay.value) * 60000
          : undefined,
    })

    if (profile === active.value) {
      scheduled.value = scheduled.value.map((e) =>
        e.id === event.id
          ? { ...e, reminders: e.reminders?.filter((r) => r.id !== rule.id) }
          : e,
      )
      reminderRevision.value++
    }
  } catch (error) {
    report(error)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <aside
    v-if="first"
    role="status"
    data-ui-sounds
    class="fixed right-5 top-5 z-40 grid w-96 max-w-[90vw] gap-3 rounded-xl border bg-card p-4 shadow-xl"
  >
    <strong class="flex items-center gap-2">
      <Bell :size="17" />
      {{ t('calendar.reminder') }} · {{ position + 1 }} / {{ due.length }}
      <template v-if="due.length > 1">
        <Button
          size="icon-sm"
          class="ml-auto"
          variant="ghost"
          :aria-label="t('kit.previousReminder')"
          @click="move(-1)"
        >
          <ChevronLeft />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          :aria-label="t('kit.nextReminder')"
          @click="move(1)"
        >
          <ChevronRight />
        </Button>
      </template>
    </strong>
    <div class="wrap-anywhere">
      {{ first.event.title }}
      <p class="text-sm text-muted-foreground">
        {{ new Date(first.time).toLocaleString(locale) }}
      </p>
    </div>
    <div class="flex gap-2">
      <Button size="sm" :disabled="saving" @click="resolve('open')">
        {{ t('kit.openEvent') }}
      </Button>
      <Button size="sm" variant="outline" :disabled="saving" @click="resolve('dismiss')">
        {{ t('kit.dismissReminder') }}
      </Button>
    </div>
    <div class="flex gap-2">
      <AppSelect
        v-model="delay"
        :aria-label="t('kit.minutes')"
        :options="
          [5, 10, 15, 30, 60].map((value) => ({
            value,
            label: value + ' ' + t('kit.minUnit'),
          }))
        "
      />
      <Button size="sm" variant="outline" :disabled="saving" @click="resolve('snooze')">
        {{ t('kit.snooze') }}
      </Button>
    </div>
  </aside>
</template>
