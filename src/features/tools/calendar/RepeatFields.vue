<script setup lang="ts">
import { ref, watch, computed } from 'vue'
import { useI18n } from 'vue-i18n'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { api, type RepeatRule } from '@/api'

const props = defineProps<{ profile: string; start: string; existing: boolean }>()
const model = defineModel<RepeatRule>()
const valid = defineModel<boolean>('valid')
const { t, locale } = useI18n()
const rule = ref<RepeatRule>(
  model.value
    ? structuredClone(JSON.parse(JSON.stringify(model.value)))
    : { frequency: 'day', interval: 1, ordinal: 0, weekdays: [] },
)
const freq = ref<string>(model.value?.frequency ?? 'none')
const ending = ref(rule.value.count ? 'Count' : rule.value.until ? 'Until' : 'Forever')
const preview = ref<string[]>([])
const weekdays = computed(() =>
  Array.from({ length: 7 }, (_, i) =>
    new Intl.DateTimeFormat(locale.value, { weekday: 'short' }).format(
      new Date(2024, 0, i + 1),
    ),
  ),
)
const ordinal = computed(() => Math.ceil(Number(props.start.slice(8, 10)) / 7) || 1)

watch(
  [rule, freq, ending, () => props.start],
  async (_, __, cleanup) => {
    let stale = false

    cleanup(() => {
      stale = true
    })

    if (freq.value === 'none') {
      model.value = undefined
      valid.value = true

      return
    }

    valid.value = false
    const value: RepeatRule = {
      frequency: freq.value as RepeatRule['frequency'],
      interval: rule.value.interval,
      weekdays: freq.value === 'week' ? rule.value.weekdays : [],
      ordinal: freq.value === 'month' ? rule.value.ordinal : 0,
      count: ending.value === 'Count' ? (rule.value.count ?? 5) : null,
      until:
        ending.value === 'Until' ? (rule.value.until ?? props.start.slice(0, 10)) : null,
    }

    model.value = value

    try {
      const list = await api(props.profile, {
        op: 'previewRule',
        start: props.start,
        rule: value,
      })

      if (!stale) {
        preview.value = list
        valid.value = list.length > 0
      }
    } catch {
      if (!stale) {
        preview.value = []
      }
    }
  },
  { deep: true, immediate: true },
)
</script>

<template>
  <div class="grid gap-2 rounded-lg border p-3 text-sm">
    <div class="flex flex-wrap items-center gap-2">
      <span>{{ t('recTitle') }}</span>
      <AppSelect
        v-model="freq"
        :options="
          (existing
            ? ['Day', 'Week', 'Month', 'Year']
            : ['None', 'Day', 'Week', 'Month', 'Year']
          ).map((k) => ({ value: k.toLowerCase(), label: t('rec' + k) }))
        "
      />
      <label v-if="freq !== 'none'">
        {{ t('recStep') }}
        <input
          type="number"
          min="1"
          max="999"
          class="w-16 rounded border p-1"
          v-model.number="rule.interval"
        />
      </label>
    </div>
    <template v-if="freq !== 'none'">
      <div v-if="freq === 'week'" class="flex flex-wrap gap-2">
        <label v-for="(label, i) in weekdays" :key="i">
          <input type="checkbox" v-model="rule.weekdays" :value="i + 1" />
          {{ label }}
        </label>
      </div>
      <AppSelect
        v-if="freq === 'month'"
        v-model="rule.ordinal"
        :options="[
          { value: 0, label: t('recDate') },
          { value: ordinal, label: t('recNth') + ' · ' + ordinal },
          { value: -1, label: t('recLast') },
        ]"
      />
      <div class="flex flex-wrap items-center gap-2">
        <AppSelect
          v-model="ending"
          :options="
            ['Forever', 'Count', 'Until'].map((value) => ({
              value,
              label: t('rec' + value),
            }))
          "
        />
        <input
          v-if="ending === 'Until'"
          type="date"
          class="rounded border p-1"
          :value="rule.until ?? start.slice(0, 10)"
          @input="rule.until = ($event.target as HTMLInputElement).value"
        />
        <input
          v-if="ending === 'Count'"
          type="number"
          min="1"
          max="100000"
          class="w-20 rounded border p-1"
          :value="rule.count ?? 5"
          @input="rule.count = Number(($event.target as HTMLInputElement).value)"
        />
      </div>
      <small class="text-muted-foreground">
        {{ preview.join(' · ') || t('recInvalid') }}
      </small>
      <small v-if="freq === 'month' || freq === 'year'">{{ t('recSkip') }}</small>
    </template>
  </div>
</template>
