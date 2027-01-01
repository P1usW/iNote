<script setup lang="ts">
import AgentHistory from './AgentHistory.vue'
import { stamp } from '../tools/activityModel'
import { computed, ref, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { useIntervalFn } from '@vueuse/core'
import { Plug, Plus, Check, ChevronLeft, Copy, History, ShieldCheck } from '@lucide/vue'
import {
  agents,
  documentKinds,
  type AgentGrant,
  type AgentClient,
  type AgentConnection,
  type AgentPolicy,
  type AgentStatus,
} from '@/api'
import { active, user } from '@/features/profiles/session'
import { folders } from '@/features/workspace/folders'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { report, run, notice } from '@/ui/feedback'
import { playUiSound } from '@/ui/sounds'

const { t, locale } = useI18n()
const profile = active.value!
const status = ref<AgentStatus>()
const historyMode = ref<'history' | 'pending' | 'draft'>('history')
const operations = [
  'create_folder',
  'update_folder',
  'move_folder',
  'delete_folder',
  'create_document',
  'update_document',
  'patch_document',
  'edit_task',
  'move_document',
  'delete_document',
  'create_calendar_event',
  'update_calendar_event',
  'delete_calendar_event',
  'create_record',
  'update_record',
  'delete_record',
  'update_profile',
  'delete_avatar',
]

function showActivity(mode: typeof historyMode.value) {
  historyMode.value = mode
  step.value = 'history'
}

function expiration(rule: AgentGrant, e: Event) {
  const value = (e.target as HTMLInputElement).value

  rule.expires = value ? Date.parse(value) : undefined
}

const step = ref<'home' | 'edit' | 'confirm' | 'rotate' | 'revoke' | 'done' | 'history'>(
  'home',
)
const current = ref<AgentConnection>()
const client = ref<AgentClient>('codex')
const clients = computed(() => [
  { value: 'codex', label: 'Codex' },
  { value: 'claudeCode', label: 'Claude Code' },
  { value: 'claudeDesktop', label: 'Claude Desktop' },
  { value: 'other', label: t('mcp.other') },
])
const name = ref('')
const cleanup = ref(false)
const snippet = ref('')
const copied = ref(false)
const sections = [
  'profile',
  'calendar',
  'diary',
  'contacts',
  'finance',
  'cards',
  'timeTracking',
  'library',
  'typing',
  'today',
  'timer',
  'http',
]
const modes = ['none', 'read', 'add', 'edit'] as const
const options = computed(() =>
  modes.map((value) => ({ value, label: t('mcp.' + value) })),
)
const formats = computed(() =>
  Object.entries(documentKinds).map(([value, d]) => ({ value, label: t(d.label) })),
)
const policy = ref<AgentPolicy>({ sections: {}, folders: {} })
const grant = (): AgentGrant => ({ mode: 'none', delete: false, formats: [] })
const folderGrant = (): AgentGrant => ({
  ...grant(),
  formats: Object.keys(documentKinds),
})
let commonRule: AgentGrant
const folderOptions = computed(() =>
  folders.value.map((f) => ({ value: f.uid, label: f.path })),
)
const roots = computed(() => [
  { value: '*', label: t('mcp.root') },
  ...folderOptions.value,
])
const allFolders = computed(() => !!policy.value.folders['*'])
const selectedFolders = computed(() =>
  Object.keys(policy.value.folders).filter((id) => id !== '*'),
)
const groups = computed(() => [
  {
    label: t('mcp.folders'),
    folders: true,
    rows: roots.value
      .filter((o) => policy.value.folders[o.value])
      .map((o) => ({
        key: o.value,
        label: o.label,
        grant: policy.value.folders[o.value],
      })),
  },
  {
    label: t('mcp.permissions'),
    folders: false,
    rows: sections.map((key) => ({
      key,
      label: label(key),
      grant: policy.value.sections[key],
    })),
  },
])
const reviewing = computed(() => step.value === 'confirm' || step.value === 'rotate')
const valid = computed(
  () =>
    name.value.trim() &&
    Object.values(policy.value.folders).every((g) => g.formats.length) &&
    [
      ...Object.values(policy.value.sections),
      ...Object.values(policy.value.folders),
    ].some((g) => g.mode !== 'none'),
)
const automatic = computed(
  () => client.value !== 'other' && !!status.value?.paths[client.value],
)
const time = (at: number) => new Date(at * 1000).toLocaleString(locale.value)
let sequence = 0

function label(key: string) {
  return t(
    key === 'profile'
      ? 'profile'
      : key === 'calendar'
        ? 'calendar.title'
        : 'kit.' + (key === 'today' ? 'todayTool' : key),
  )
}

function summary(connection: AgentConnection) {
  const folders = roots.value.flatMap((o) => {
    const g = connection.policy.folders[o.value]

    return g && g.mode !== 'none'
      ? [
          o.label +
            ' · ' +
            t('mcp.' + g.mode) +
            (g.expires ? ' · ' + time(g.expires / 1000) : ''),
        ]
      : []
  })
  const personal = sections.flatMap((key) => {
    const g = connection.policy.sections[key]

    return g && g.mode !== 'none'
      ? [
          label(key) +
            ' · ' +
            t('mcp.' + g.mode) +
            (g.expires ? ' · ' + time(g.expires / 1000) : ''),
        ]
      : []
  })

  return [...folders, ...personal].join('  /  ') || t('mcp.noItems')
}

async function refresh() {
  const order = ++sequence
  const result = await agents(profile, { type: 'status' })

  if (order === sequence && active.value === profile) {
    status.value = result
  }
}

onMounted(() => refresh().catch(report))
useIntervalFn(() => {
  if (step.value === 'home' || step.value === 'history') {
    return refresh().catch(report)
  }
}, 4000)

function home() {
  snippet.value = ''
  copied.value = false
  current.value = undefined
  step.value = 'home'
}

function changeClient(value: AgentClient) {
  const before = clients.value.find((o) => o.value === client.value)?.label

  if (!name.value || name.value === before) {
    name.value = clients.value.find((o) => o.value === value)?.label ?? ''
  }

  client.value = value
}

function open(action: 'edit' | 'rotate' | 'revoke', connection?: AgentConnection) {
  current.value = connection
  client.value = connection?.client ?? 'codex'
  name.value = connection?.name ?? 'Codex'
  cleanup.value = !!connection?.managed
  policy.value = connection
    ? JSON.parse(JSON.stringify(connection.policy))
    : { sections: {}, folders: {} }

  policy.value.approvals ??= []

  for (const key of sections) {
    policy.value.sections[key] ??= grant()
  }

  commonRule = policy.value.folders['*'] ?? folderGrant()
  chooseFolders(
    folderOptions.value.filter((o) => policy.value.folders[o.value]).map((o) => o.value),
  )
  step.value = action
}

function chooseFolders(keys: string[], all = allFolders.value) {
  const rules = Object.fromEntries(
    keys.map((id) => [id, policy.value.folders[id] ?? folderGrant()]),
  )

  if (all) {
    rules['*'] = commonRule
  }

  policy.value.folders = rules
}

function toggleAllFolders(enabled: boolean) {
  chooseFolders(selectedFolders.value, enabled)
  playUiSound(enabled ? 'toggleOn' : 'toggleOff')
}

function setMode(g: AgentGrant, mode: AgentGrant['mode']) {
  g.mode = mode

  if (mode !== 'edit') {
    g.delete = false
  }
}

function applyAll(mode: AgentGrant['mode']) {
  chooseFolders([], true)

  for (const g of [
    ...Object.values(policy.value.sections),
    ...Object.values(policy.value.folders),
  ]) {
    setMode(
      g,
      mode === 'add' &&
        [
          policy.value.sections.profile,
          policy.value.sections.today,
          policy.value.sections.timer,
        ].includes(g)
        ? 'none'
        : mode,
    )
    g.delete = false
  }
}

function toggle(enabled: boolean, c?: AgentConnection) {
  return run(async () => {
    await agents(
      profile,
      c ? { type: 'toggle', id: c.id, enabled } : { type: 'enable', enabled },
    )
    await refresh()
  })
}

function submit(auto: boolean) {
  return run(async () => {
    const c = current.value

    if (step.value === 'revoke' && c) {
      try {
        await agents(profile, { type: 'revoke', id: c.id, cleanup: cleanup.value })
      } finally {
        home()
        await refresh()
      }

      return
    }

    const form = { name: name.value.trim(), policy: policy.value }

    if (c && step.value !== 'rotate') {
      await agents(profile, { type: 'change', id: c.id, ...form })
      home()
    } else {
      const result = await agents(
        profile,
        c
          ? { type: 'rotate', id: c.id, automatic: auto }
          : { type: 'create', client: client.value, automatic: auto, ...form },
      )

      snippet.value = result?.snippet ?? ''
      step.value = 'done'
    }

    await refresh()
  })
}

async function copy() {
  try {
    await navigator.clipboard.writeText(snippet.value)
    copied.value = true
    notice.value = t('mcp.copied')
  } catch (e) {
    report(e)
  }
}
</script>

<template>
  <div v-if="status" class="agents">
    <template v-if="step === 'home'">
      <div class="setting-row">
        <div>
          <label for="allow-agents">{{ t('mcp.enable') }} · {{ user?.login }}</label>
          <p>{{ t('mcp.intro') }}</p>
        </div>
        <Switch
          id="allow-agents"
          :model-value="status.enabled"
          @update:model-value="toggle($event)"
        />
      </div>
      <p class="text-sm">{{ t('agentNotice') }}</p>
      <p v-if="!status.available" class="text-destructive">{{ t('mcp.missing') }}</p>
      <div class="bar">
        <Button :disabled="!status.enabled || !status.available" @click="open('edit')">
          <Plus />
          {{ t('mcp.new') }}
        </Button>
        <Button variant="outline" @click="showActivity('pending')">
          {{ t('agentQueue') }} ·
          {{ status.actions.filter((r) => r.status === 'pending').length }}
        </Button>
        <Button variant="outline" @click="showActivity('draft')">
          {{ t('agentSpaces') }}
        </Button>
        <Button variant="outline" @click="showActivity('history')">
          <History />
          {{ t('mcp.history') }}
        </Button>
      </div>
      <div v-if="!status.connections.length" class="empty">
        <Plug class="size-7" />
        <p>{{ t('mcp.empty') }}</p>
      </div>
      <section v-for="c in status.connections" :key="c.id" class="card">
        <div class="bar">
          <strong class="mr-auto">{{ c.name }}</strong>
          <span
            class="state"
            :class="{ online: c.connected && status.enabled && c.enabled }"
          >
            {{
              t(
                'mcp.' +
                  (!status.enabled || !c.enabled
                    ? 'paused'
                    : c.connected
                      ? 'connected'
                      : 'idle'),
              )
            }}
          </span>
        </div>
        <p>{{ summary(c) }}</p>
        <p>
          {{ t('agentWaiting') }} ·
          {{
            status.actions.filter((r) => r.connection === c.id && r.status === 'pending')
              .length
          }}
        </p>
        <p v-if="c.lastUsed">{{ t('mcp.activity') }} · {{ time(c.lastUsed) }}</p>
        <div class="bar">
          <Button size="sm" variant="outline" @click="open('edit', c)">
            {{ t('mcp.manage') }}
          </Button>
          <Button size="sm" variant="outline" @click="toggle(!c.enabled, c)">
            {{ t(c.enabled ? 'mcp.pause' : 'mcp.resume') }}
          </Button>
          <Button size="sm" variant="ghost" @click="open('rotate', c)">
            {{ t('mcp.rotate') }}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            class="text-destructive"
            @click="open('revoke', c)"
          >
            {{ t('mcp.revoke') }}
          </Button>
        </div>
      </section>
    </template>
    <template v-else>
      <div class="bar">
        <Button variant="ghost" size="sm" @click="home">
          <ChevronLeft />
          {{ t('back') }}
        </Button>
        <strong>
          {{
            step === 'history'
              ? t(
                  historyMode === 'pending'
                    ? 'agentQueue'
                    : historyMode === 'draft'
                      ? 'agentSpaces'
                      : 'mcp.history',
                )
              : step === 'done'
                ? t('mcp.config')
                : name
          }}
        </strong>
      </div>
      <template v-if="step === 'history'">
        <AgentHistory :mode="historyMode" :rows="status.actions" @refresh="refresh" />
        <details v-if="historyMode === 'history'">
          <summary class="cursor-pointer">{{ t('agentLegacy') }}</summary>
          <p v-if="!status.history.length">{{ t('mcp.noHistory') }}</p>
          <div v-for="(row, i) in status.history" :key="i" class="log">
            <p>
              {{ time(row.at) }} · {{ row.agent }} ·
              <span :class="{ 'text-destructive': !row.success }">
                {{ t(row.success ? 'mcp.success' : 'mcp.failed') }}
              </span>
            </p>
            <div>{{ row.operation }} {{ row.target }}</div>
          </div>
        </details>
      </template>
      <section v-else-if="step === 'revoke'" class="card">
        <strong>{{ t('mcp.revoke') }} · {{ name }}</strong>
        <template v-if="current?.managed">
          <p>{{ t('mcp.disconnect') }}</p>
          <label>
            <input v-model="cleanup" type="checkbox" />
            {{ t('mcp.cleanup') }}
          </label>
          <code>{{ status.paths[client] }}</code>
        </template>
        <div class="bar">
          <Button variant="destructive" @click="submit(false)">
            {{ t('mcp.revoke') }}
          </Button>
          <Button variant="outline" @click="home">{{ t('cancel') }}</Button>
        </div>
      </section>
      <section v-else-if="step === 'done'" class="card">
        <template v-if="snippet">
          <p>{{ t('mcp.manualHint') }}</p>
          <code>{{ status.paths[client] }}</code>
          <textarea
            readonly
            rows="9"
            :value="snippet"
            @focus="($event.target as HTMLTextAreaElement).select()"
          />
          <Button variant="outline" @click="copy">
            <Check v-if="copied" />
            <Copy v-else />
            {{ t('copy') }}
          </Button>
        </template>
        <p>{{ t('mcp.restart') }}</p>
        <div>
          <Button @click="home">{{ t('close') }}</Button>
        </div>
      </section>
      <template v-else>
        <template v-if="!reviewing">
          <div v-if="!current" class="line">
            <label for="agent-client">{{ t('mcp.client') }}</label>
            <AppSelect
              id="agent-client"
              :model-value="client"
              :options="clients"
              @change="changeClient($event as AgentClient)"
            />
          </div>
          <div class="line">
            <label for="agent-name">{{ t('name') }}</label>
            <Input id="agent-name" v-model="name" maxlength="48" />
          </div>
          <p>{{ t('mcp.hint') }}</p>
          <div class="line">
            <span>{{ t('mcp.all') }}</span>
            <AppSelect
              :options="options"
              :aria-label="t('mcp.all')"
              @change="applyAll($event as AgentGrant['mode'])"
            />
          </div>
        </template>
        <div class="grid gap-2">
          <strong>{{ t('agentApproval') }}</strong>
          <AppSelect
            multiple
            v-if="!reviewing"
            v-model="policy.approvals"
            :options="operations.map((value) => ({ value, label: value }))"
          />
          <small v-else>{{ policy.approvals?.join(', ') || '—' }}</small>
        </div>
        <div v-for="group in groups" :key="group.label">
          <div class="line">
            <strong>{{ group.label }}</strong>
            <label v-if="group.folders && !reviewing" class="all-folders">
              {{ t('mcp.commonRule') }}
              <Switch
                class="after:inset-x-0"
                :model-value="allFolders"
                @update:model-value="toggleAllFolders"
              />
            </label>
          </div>
          <div v-if="group.folders && !reviewing" class="folder-picker">
            <div class="line">
              <label for="agent-folders">
                {{ t(allFolders ? 'mcp.overrides' : 'mcp.selectedFolders') }}
              </label>
              <AppSelect
                id="agent-folders"
                multiple
                aria-describedby="agent-folders-hint"
                :model-value="selectedFolders"
                :options="folderOptions"
                :disabled="!folderOptions.length"
                :placeholder="
                  t(folderOptions.length ? 'mcp.chooseFolders' : 'mcp.noFolders')
                "
                @change="chooseFolders($event)"
              />
            </div>
            <p id="agent-folders-hint">
              {{ t(allFolders ? 'mcp.scopeAll' : 'mcp.scope') }}
            </p>
          </div>
          <template v-for="row in group.rows" :key="row.key">
            <div
              v-if="!reviewing || group.folders || row.grant.mode !== 'none'"
              class="grant"
            >
              <div class="line">
                <span>{{ row.label }}</span>
                <span v-if="reviewing">
                  {{ t('mcp.' + row.grant.mode) }}
                  {{ row.grant.delete ? ' + ' + t('mcp.delete') : '' }}
                </span>
                <div v-else class="grant-controls">
                  <AppSelect
                    :aria-label="row.label"
                    :model-value="row.grant.mode"
                    :options="
                      options.filter(
                        (o) =>
                          o.value !== 'add' ||
                          !['profile', 'today', 'timer'].includes(row.key) ||
                          group.folders,
                      )
                    "
                    @change="setMode(row.grant, $event as AgentGrant['mode'])"
                  />
                  <label
                    class="delete"
                    :class="{ 'opacity-40': row.grant.mode !== 'edit' }"
                  >
                    <input
                      v-model="row.grant.delete"
                      type="checkbox"
                      :disabled="row.grant.mode !== 'edit'"
                    />
                    {{ t('mcp.delete') }}
                  </label>
                </div>
              </div>
              <label v-if="row.grant.mode !== 'none'" class="line">
                {{ t('agentExpiry') }}
                <input
                  v-if="!reviewing"
                  type="datetime-local"
                  class="rounded-md border bg-background p-1"
                  :value="row.grant.expires ? stamp(row.grant.expires).slice(0, 16) : ''"
                  @change="expiration(row.grant, $event)"
                />
                <small v-else>
                  {{ row.grant.expires ? time(row.grant.expires / 1000) : '—' }}
                </small>
              </label>
              <div v-if="group.folders" class="line">
                <span>{{ t('mcp.types') }}</span>
                <small v-if="reviewing">{{ row.grant.formats.join(', ') }}</small>
                <AppSelect
                  v-else
                  v-model="row.grant.formats"
                  multiple
                  :all-label="t('mcp.allTypes')"
                  :options="formats"
                  :aria-label="t('mcp.types')"
                />
              </div>
            </div>
          </template>
        </div>
        <template v-if="reviewing">
          <section class="card">
            <strong v-if="step === 'rotate'">{{ t('mcp.replace') }}</strong>
            <p>{{ t('mcp.privacy') }}</p>
            <code>
              {{
                [
                  status.command,
                  ...status.args,
                  '--connection',
                  current?.id ?? '‹ID›',
                ].join(' ')
              }}
            </code>
            <template v-if="automatic && (!current || step === 'rotate')">
              <strong>{{ t('mcp.confirmWrite') }}</strong>
              <code>{{ status.paths[client] }}</code>
              <p>{{ t('mcp.autoHint') }}</p>
            </template>
          </section>
          <div class="bar">
            <Button v-if="step === 'confirm' && current" @click="submit(false)">
              {{ t('apply') }}
            </Button>
            <template v-else>
              <Button v-if="automatic" @click="submit(true)">
                {{ t('mcp.confirm') }}
              </Button>
              <Button variant="outline" @click="submit(false)">
                {{ t('mcp.manual') }}
              </Button>
            </template>
            <Button variant="ghost" @click="step === 'rotate' ? home() : (step = 'edit')">
              {{ t('cancel') }}
            </Button>
          </div>
        </template>
        <div v-else class="bar">
          <Button :disabled="!valid" @click="step = 'confirm'">
            <ShieldCheck />
            {{ t('mcp.review') }}
          </Button>
          <Button variant="outline" @click="home">{{ t('cancel') }}</Button>
        </div>
      </template>
    </template>
  </div>
</template>

<style scoped>
.agents,
.card {
  display: flex;
  flex-direction: column;
  gap: 14px;
  min-width: 0;
  overflow-wrap: anywhere;
}
.agents {
  padding-block: 12px 40px;
}
.agents p,
.log,
small {
  font-size: 13px;
}
.bar,
.line,
.empty {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.line {
  justify-content: space-between;
}
.line > :first-child {
  flex: 1;
  min-width: 96px;
}
.line > :deep([data-slot='select-trigger']),
.line > #agent-name,
.grant-controls {
  min-width: 0;
  width: min(100%, 320px);
  margin-inline-start: auto;
}
.grant-controls,
.all-folders,
.delete {
  display: flex;
  align-items: center;
  gap: 10px;
}
.grant-controls :deep([data-slot='select-trigger']) {
  flex: 1;
}
.all-folders {
  font-size: 13px;
  cursor: pointer;
}
.folder-picker {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 8px;
  padding-block: 12px 4px;
}
.card,
.empty {
  padding: 18px;
  border: 1px solid var(--border);
  border-radius: 12px;
}
.empty {
  justify-content: center;
  flex-direction: column;
  color: var(--muted-foreground);
  text-align: center;
  padding: 36px 16px;
}
.state {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--muted-foreground);
  font-size: 12px;
}
.state:before {
  content: '';
  border-radius: 50%;
  width: 7px;
  height: 7px;
  background: currentColor;
}
.online:before {
  background: #1ca56f;
}
.grant,
.log {
  padding: 10px 0;
  border-bottom: 1px solid var(--border);
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 8px;
  font-size: 13px;
}
.delete {
  gap: 5px;
  white-space: nowrap;
  font-size: 12px;
}
input[type='checkbox'] {
  accent-color: var(--primary);
}
code,
textarea {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 12px;
  user-select: text;
  background: var(--muted);
  padding: 10px;
  border-radius: 6px;
}
textarea {
  width: 100%;
  font-family: monospace;
}
</style>
