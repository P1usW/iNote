<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Cloud,
  CloudDownload,
  CloudUpload,
  RefreshCw,
  LockKeyhole,
  ExternalLink,
  ShieldCheck,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { api, observedRevision, openLink } from '@/api'
import {
  active,
  applySnapshot,
  externalGeneration,
  session,
  user,
} from '@/features/profiles/session'
import { loadFolders } from '@/features/workspace/folders'
import { flushAll } from '../workspace/tabs'
import { flushDraft } from '@/features/tools/drafts'
import { voice, pendingClip } from '../tools/recorder'
import { todayPrefs, initialPrefs } from '@/features/tools/personal'
import { ask, prompt } from '@/ui/pageActions'
import { notice, report } from '@/ui/feedback'
import {
  account,
  checkVersions,
  checkedAt,
  current,
  failure,
  issue,
  profiles,
  remote,
  syncCommand,
  syncing,
  type Published,
} from './sync'

const { t, locale } = useI18n()
const code = ref('')
const password = ref('')
const recovery = ref('')
const byKey = ref(false)
const working = ref(false)
const warning = ref('')
let timer: ReturnType<typeof setTimeout> | undefined
let closed = false

const locked = computed(() => working.value || syncing.value)
const date = (value: number) =>
  new Date(value).toLocaleString(locale.value, { dateStyle: 'short', timeStyle: 'short' })

async function installApp() {
  const slug = account.value?.slug

  if (slug) {
    await openLink(`https://github.com/apps/${slug}/installations/new`)
  }
}

function onReturn() {
  if (remote.value?.state === 'install' && !locked.value) {
    return perform(checkVersions)
  }
}

onMounted(async () => {
  window.addEventListener('focus', onReturn)
  await checkVersions()
})

onBeforeUnmount(() => {
  window.removeEventListener('focus', onReturn)
  closed = true
  clearTimeout(timer)

  if (code.value) {
    syncCommand({ op: 'cancel' }).catch(() => undefined)
  }
})

async function perform(action: () => Promise<void>) {
  if (working.value) {
    return
  }

  working.value = true
  warning.value = ''

  try {
    await action()
  } catch (cause) {
    warning.value = failure(cause)
  } finally {
    working.value = false
  }
}

function schedule(interval: number) {
  if (closed || !code.value) {
    return
  }

  timer = setTimeout(
    () =>
      perform(async () => {
        try {
          const result = await syncCommand<{ connected?: boolean; interval: number }>({
            op: 'poll',
          })

          if (result.connected) {
            code.value = ''
            await checkVersions()

            if (!closed && remote.value?.state === 'install') {
              await installApp()
            }
          } else {
            schedule(result.interval)
          }
        } catch (e) {
          code.value = ''
          throw e
        }
      }),
    interval * 1000,
  )
}

function connect() {
  return perform(async () => {
    const result = await syncCommand<{ code: string; interval: number }>({
      op: 'connect',
    })

    if (closed) {
      await syncCommand({ op: 'cancel' })

      return
    }

    code.value = result.code

    try {
      await openLink('https://github.com/login/device')
    } finally {
      schedule(result.interval)
    }
  })
}

function cancel() {
  clearTimeout(timer)
  code.value = ''

  return perform(() => syncCommand({ op: 'cancel' }))
}

async function apply(action: () => Promise<void>) {
  try {
    await action()
    password.value = ''
    recovery.value = ''
    byKey.value = false
    warning.value = ''
    await checkVersions()
  } catch (cause) {
    await checkVersions()

    if (['changed', 'externalConflict', 'sessionChanged'].includes(String(cause))) {
      prompt.value = null
    }

    throw failure(cause)
  }
}

function repository(disconnect = false) {
  ask({
    title: t(disconnect ? 'sync.disconnect' : 'sync.create'),
    description: t(disconnect ? 'sync.disconnectHint' : 'sync.createHint', {
      login: account.value?.login,
    }),
    confirm: t(disconnect ? 'sync.disconnect' : 'sync.create'),
    danger: disconnect,
    submit: () => apply(() => syncCommand({ op: disconnect ? 'disconnect' : 'create' })),
  })
}

function toggleKey() {
  byKey.value = !byKey.value
  password.value = ''
}

function openVault() {
  return perform(async () => {
    if (remote.value?.state === 'new') {
      if (!recovery.value) {
        if (!password.value.trim() || Array.from(password.value).length < 10) {
          throw 'password'
        }

        recovery.value = await syncCommand<string>({ op: 'generate' })

        return
      }

      await syncCommand({
        op: 'setup',
        password: password.value,
        recovery: recovery.value,
      })
    } else {
      await syncCommand({ op: 'unlock', secret: password.value, recovery: byKey.value })
    }

    recovery.value = ''
    password.value = ''
    await checkVersions()
  })
}

function publish() {
  const row = current.value
  const profile = active.value
  const conflict = !!row && row.behind !== 0

  ask({
    title: t('sync.publishTitle', { name: user.value?.login }),
    description: conflict
      ? t('sync.publishWarning', { version: row.version, date: date(row.at * 1000) })
      : t('sync.publishHint', { login: account.value?.login }),
    confirm: t('sync.export'),
    danger: conflict,
    async submit() {
      if (profile !== active.value) {
        throw failure('sessionChanged')
      }

      await flushDraft()
      await flushAll()
      await apply(() => syncCommand({ op: 'export', seen: row?.snapshot ?? null }))
      notice.value = t('sync.sent')
    },
  })
}

function restore(row: Published) {
  const local = session.value.profiles.find((p) => p.id === row.id)
  const collision =
    !local &&
    session.value.profiles.some((p) => p.login.toLowerCase() === row.login.toLowerCase())
  const profile = active.value
  const name = local?.login ?? row.login

  ask({
    title: t('sync.importTitle', { name, version: row.version }),
    description: local
      ? t('sync.replaceHint', { name })
      : t(collision ? 'sync.rename' : 'sync.newProfile'),
    text: collision ? row.login + ' (2)' : undefined,
    confirm: t(local ? 'sync.replace' : 'sync.import'),
    danger: !!local,
    async submit(rename) {
      if (profile === row.id && (voice.recording || voice.saving || pendingClip.value)) {
        throw t('kit.micBeforeImport')
      }

      if (profile !== active.value || !!local !== (row.local.revision !== null)) {
        throw failure('sessionChanged')
      }

      await flushDraft()
      await flushAll()
      await apply(() =>
        syncCommand({
          op: 'import',
          id: row.id,
          seen: row.snapshot,
          revision: row.local.revision,
          rename: collision ? rename : undefined,
        }),
      )
      // The import is committed. A refresh error must not offer to run it again.
      prompt.value = null
      const snapshot = await api(profile, { op: 'bootstrap' })

      applySnapshot(snapshot)

      if (profile === row.id) {
        observedRevision.set(profile, snapshot.externalRevision)
        const prefs = await api<ReturnType<typeof initialPrefs>>(profile, {
          op: 'listRecords',
          kind: 'today_preferences',
        })

        todayPrefs.value = prefs[0] ?? initialPrefs()
        await loadFolders()
        externalGeneration.value++
      }

      notice.value = t('sync.received')
    },
  })
}

function link(url: string) {
  return openLink(url).catch(report)
}
</script>

<template>
  <div class="sync-panel" :aria-busy="locked">
    <div class="setting-row">
      <div>
        <h2 class="flex items-center gap-2">
          <Cloud class="size-5" />
          GitHub
        </h2>
        <p v-if="account?.login">{{ account.login }}/inote-data</p>
        <p v-else>{{ t('sync.intro') }}</p>
      </div>
      <Button
        v-if="account?.login"
        variant="outline"
        :disabled="locked"
        @click="repository(true)"
      >
        {{ t('sync.disconnect') }}
      </Button>
    </div>

    <div v-if="locked" role="status" class="py-3 text-sm text-muted-foreground">
      {{ t('sync.working') }}
    </div>
    <p v-if="warning || issue" role="alert" class="form-error mt-3">
      {{ warning || failure(issue) }}
    </p>
    <p v-if="account?.login && !account.saved" class="hint">{{ t('sync.temporary') }}</p>

    <section v-if="code" class="setting-section">
      <h2>{{ t('sync.confirm') }}</h2>
      <p>{{ t('sync.codeHint') }}</p>
      <code class="my-4 block select-all text-xl tracking-widest">{{ code }}</code>
      <div class="actions">
        <Button :disabled="working" @click="link('https://github.com/login/device')">
          <ExternalLink />
          github.com/login/device
        </Button>
        <Button variant="outline" :disabled="working" @click="cancel">
          {{ t('cancel') }}
        </Button>
      </div>
    </section>

    <section v-else-if="account && !account.configured" class="setting-section">
      <p role="status">{{ t('sync.configuration') }}</p>
    </section>

    <section
      v-else-if="account && (!account.login || issue === 'signIn')"
      class="setting-section"
    >
      <Button :disabled="locked" @click="connect">
        <ExternalLink />
        {{ t('sync.connect') }}
      </Button>
      <p class="hint">{{ t('sync.connectHint') }}</p>
    </section>

    <template v-else-if="account?.login">
      <div class="setting-row">
        <div>
          <span>{{ t('sync.versions') }}</span>
          <p v-if="checkedAt">{{ t('sync.checked', { date: date(checkedAt) }) }}</p>
          <p v-else>{{ t('sync.checkHint') }}</p>
        </div>
        <Button variant="outline" :disabled="locked" @click="perform(checkVersions)">
          <RefreshCw />
          {{ t('sync.check') }}
        </Button>
      </div>

      <section
        v-if="
          remote?.state === 'install' ||
          remote?.state === 'missing' ||
          issue === 'access' ||
          issue === 'notFound'
        "
        class="setting-section"
      >
        <h2>{{ t('sync.repo') }}</h2>
        <p>
          {{ t(remote?.state === 'install' ? 'sync.firstInstall' : 'sync.installHint') }}
        </p>
        <div class="actions">
          <Button
            v-if="remote?.state === 'missing'"
            :disabled="locked"
            @click="repository()"
          >
            {{ t('sync.create') }}
          </Button>
          <Button variant="outline" :disabled="locked" @click="perform(installApp)">
            <ExternalLink />
            {{ t('sync.install') }}
          </Button>
        </div>
      </section>

      <section
        v-if="remote?.state === 'new' || remote?.state === 'locked'"
        class="setting-section"
      >
        <h2 class="flex items-center gap-2">
          <LockKeyhole class="size-4" />
          {{ t(remote.state === 'new' ? 'sync.protect' : 'sync.unlock') }}
        </h2>
        <p>{{ t(remote.state === 'new' ? 'sync.passwordHint' : 'sync.unlockHint') }}</p>
        <form class="mt-4 grid max-w-lg gap-3" @submit.prevent="openVault">
          <label>
            {{ t(byKey && remote.state === 'locked' ? 'sync.key' : 'sync.password') }}
            <Input
              v-model="password"
              type="password"
              :autocomplete="remote.state === 'new' ? 'new-password' : 'off'"
              required
              :minlength="remote.state === 'new' ? 10 : 1"
              :readonly="!!recovery && remote.state === 'new'"
            />
          </label>
          <template v-if="recovery && remote.state === 'new'">
            <div class="rounded-lg border p-4">
              <strong>{{ t('sync.key') }}</strong>
              <code class="my-2 block select-all break-all text-base">
                {{ recovery }}
              </code>
              <p>{{ t('sync.saveKey') }}</p>
            </div>
          </template>
          <div class="flex flex-wrap gap-2">
            <Button type="submit" :disabled="locked || !password">
              {{
                t(
                  remote.state === 'locked'
                    ? 'sync.unlock'
                    : recovery
                      ? 'sync.saved'
                      : 'sync.generate',
                )
              }}
            </Button>
            <Button
              v-if="recovery && remote.state === 'new'"
              type="button"
              variant="outline"
              :disabled="locked"
              @click="recovery = ''"
            >
              {{ t('cancel') }}
            </Button>
            <Button
              v-if="remote.state === 'locked'"
              type="button"
              variant="outline"
              :disabled="locked"
              @click="toggleKey"
            >
              {{ t(byKey ? 'sync.usePassword' : 'sync.useKey') }}
            </Button>
          </div>
        </form>
      </section>

      <template v-if="remote?.state === 'ready'">
        <div class="setting-row">
          <div>
            <h2 class="flex items-center gap-2">
              <ShieldCheck class="size-4" />
              {{ t('sync.profiles') }}
            </h2>
            <p>{{ user ? t('sync.active', { name: user.login }) : t('sync.choose') }}</p>
          </div>
          <Button v-if="user" :disabled="locked" @click="publish">
            <CloudUpload />
            {{ t('sync.export') }}
          </Button>
        </div>
        <p v-if="!profiles.length" class="hint">{{ t('sync.empty') }}</p>
        <div v-for="row in profiles" :key="row.id" class="setting-row">
          <div class="min-w-0 break-words">
            <h3 class="font-semibold">{{ row.login }}</h3>
            <p>
              {{ t('sync.remote', { version: row.version, date: date(row.at * 1000) }) }}
            </p>
            <p v-if="row.local.revision === null">{{ t('sync.absent') }}</p>
            <p v-else-if="row.behind === null">{{ t('sync.unknown') }}</p>
            <p v-else>
              {{ t('sync.base', { version: row.version - row.behind }) }} ·
              <strong v-if="row.behind" class="text-foreground">
                {{ t('sync.newer', { count: row.behind }) }}
              </strong>
              <span v-else>{{ t('sync.current') }}</span>
            </p>
            <p v-if="row.local.possiblyChanged">{{ t('sync.edited') }}</p>
            <p v-if="row.local.tracking">{{ t('sync.errors.tracking') }}</p>
          </div>
          <Button
            :disabled="locked || row.local.tracking"
            :variant="row.behind ? 'default' : 'outline'"
            @click="restore(row)"
          >
            <CloudDownload />
            {{ t('sync.import') }} v{{ row.version }}
          </Button>
        </div>
      </template>
    </template>
  </div>
</template>

<style scoped>
.sync-panel .setting-row,
.sync-panel .actions {
  flex-wrap: wrap;
}
.sync-panel .setting-row > div {
  flex: 1 1 16rem;
}
.sync-panel label {
  display: grid;
  gap: 6px;
  max-width: 30rem;
  font-size: 13px;
}
.sync-panel .hint {
  margin-top: 12px;
  font-size: 13px;
  color: var(--muted-foreground);
}
</style>
