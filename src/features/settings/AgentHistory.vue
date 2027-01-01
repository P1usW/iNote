<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { agents, type AgentActivity, type AgentReview, type AgentUndo } from '@/api'
import { active } from '../profiles/session'
import { flushAll, syncDesks } from '../workspace/tabs'
import { loadFolders } from '../workspace/folders'
import { flushDraft } from '../tools/drafts'
import { run } from '@/ui/feedback'
import { ask } from '@/ui/pageActions'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { Button } from '@/components/ui/button'
import DiffView from '../tools/DiffView.vue'
import '../tools/tools.css'

const props = defineProps<{
  mode: 'pending' | 'draft' | 'history'
  rows: AgentActivity[]
}>()
const emit = defineEmits<{ refresh: [] }>()
const profile = active.value!
const { t, locale } = useI18n()
const filter = ref('')
const selected = ref<string[]>([])
const review = ref<AgentReview>()
const detail = ref('')
const undo = ref<AgentUndo>()
const options = ref({ spaces: false, fold: false, json: false })
const connections = computed(() => [
  { label: t('agentAll'), value: '' },
  ...Array.from(
    new Map(props.rows.map((r) => [r.connection, r.agent])),
    ([value, label]) => ({ value, label }),
  ),
])
const groups = computed(() => {
  const map = new Map<string, AgentActivity[]>()

  for (const row of props.rows) {
    if (filter.value && row.connection !== filter.value) {
      continue
    }

    if (props.mode !== 'history' && props.mode !== row.status) {
      continue
    }

    const group = map.get(row.session) ?? []

    group.push(row)
    map.set(row.session, group)
  }

  return [...map.values()]
})
const reversible = (r: AgentActivity) => ['approved', 'applied'].includes(r.status)

function text(v: unknown) {
  return v == null ? '' : typeof v === 'string' ? v : JSON.stringify(v, null, 2)
}

function inspect(id: string) {
  return run(async () => {
    if (detail.value === id) {
      detail.value = ''

      return
    }

    review.value = await agents(profile, { type: 'review', id })
    detail.value = id
  })
}

async function flush() {
  await flushAll()
  await flushDraft()
}

async function updated() {
  detail.value = ''
  undo.value = undefined
  selected.value = []
  emit('refresh')
  await loadFolders()
  await syncDesks()
}

function decide(id: string, approve: boolean) {
  return run(async () => {
    if (approve) {
      await flush()
    }

    try {
      await agents(profile, { type: 'decide', id, approve, token: review.value?.token })
    } catch (error) {
      detail.value = ''
      throw error
    }

    await updated()
  })
}

function reverse(confirm = false) {
  return run(async () => {
    await flush()
    const result = await agents(profile, {
      type: 'undo',
      ids: selected.value,
      token: confirm ? undo.value?.token : undefined,
    })

    if (confirm) {
      await updated()
    } else {
      undo.value = result
    }
  })
}

function clear() {
  ask({
    title: t('agentClear'),
    danger: true,
    confirm: t('agentClear'),
    submit: async () => {
      await agents(profile, { type: 'clearHistory' })
      selected.value = []
      undo.value = undefined
      detail.value = ''
      emit('refresh')
    },
  })
}
</script>

<template>
  <div class="kit grid gap-3">
    <div class="line">
      <AppSelect
        v-model="filter"
        :options="connections"
        @change="
          () => {
            selected = []
            undo = undefined
          }
        "
      />
      <Button v-if="mode === 'history' && selected.length" @click="reverse()">
        {{ t('agentUndo') }} · {{ selected.length }}
      </Button>
      <Button v-if="mode === 'history'" variant="outline" @click="clear">
        {{ t('agentClear') }}
      </Button>
    </div>
    <article v-if="undo" class="panel">
      <div v-for="(change, i) in undo.changes" :key="i">
        <b>{{ change.target }}</b>
        <div class="max-h-64 overflow-auto">
          <DiffView
            :left="text(change.before)"
            :right="text(change.after)"
            v-model="options"
          />
        </div>
      </div>
      <div class="line">
        <Button variant="destructive" @click="reverse(true)">
          {{ t('agentRevert') }}
        </Button>
        <Button variant="outline" @click="undo = undefined">{{ t('cancel') }}</Button>
      </div>
    </article>
    <p v-if="!groups.length">{{ t('mcp.noHistory') }}</p>
    <details
      v-for="group in groups"
      :key="group[0].session"
      class="rounded-xl border p-3"
      :open="mode !== 'history' || groups.length === 1"
    >
      <summary class="cursor-pointer font-semibold">
        {{ group[0].agent }} · {{ t('agentSession') }}
        {{ group[0].session.slice(0, 8) }} ·
        {{ new Date(group[0].at * 1000).toLocaleString(locale) }} ({{ group.length }})
      </summary>
      <Button
        v-if="mode === 'history' && group.some(reversible)"
        size="sm"
        variant="outline"
        @click="
          () => {
            selected = group.filter(reversible).map((r) => r.id)
            undo = undefined
          }
        "
      >
        {{ t('agentSelect') }}
      </Button>
      <article
        v-for="row in group"
        :key="row.id"
        class="grid min-w-0 gap-2 border-t py-2"
      >
        <div class="line text-sm">
          <input
            v-if="mode === 'history' && reversible(row)"
            type="checkbox"
            v-model="selected"
            :value="row.id"
            @change="undo = undefined"
          />
          <span class="grow wrap-anywhere">
            {{ new Date(row.at * 1000).toLocaleTimeString(locale) }} · {{ row.task }}
            {{ row.operation }} {{ row.target }}
          </span>
          <span :class="{ 'text-destructive': ['error', 'denied'].includes(row.status) }">
            {{ t('agentStatus' + row.status) }}
          </span>
          <Button
            v-if="!['error', 'denied', 'read'].includes(row.status)"
            variant="outline"
            size="sm"
            @click="inspect(row.id)"
          >
            {{ t('agentReview') }}
          </Button>
          <Button
            v-if="['pending', 'draft'].includes(row.status)"
            size="sm"
            variant="ghost"
            @click="decide(row.id, false)"
          >
            {{ t('agentReject') }}
          </Button>
        </div>
        <template v-if="detail === row.id && review">
          <p v-if="review.changed" class="text-destructive">{{ t('agentChanged') }}</p>
          <small>{{ t('agentBefore') }} → {{ t('agentAfter') }}</small>
          <div class="max-h-96 overflow-auto">
            <DiffView
              :left="text(review.before)"
              :right="text(review.after)"
              v-model="options"
            />
          </div>
          <Button v-if="review.token" @click="decide(row.id, true)">
            {{ t(row.status === 'draft' ? 'agentPublish' : 'agentApprove') }}
          </Button>
        </template>
      </article>
    </details>
  </div>
</template>
