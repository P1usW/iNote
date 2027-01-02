<script setup lang="ts">
import { toggleDetails } from '@/ui/motion'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { ref, computed, onBeforeUnmount, watch } from 'vue'
import { useJob } from './worker'
import { invoke } from '@tauri-apps/api/core'
import { watchOnce } from '@vueuse/core'
import { active } from '@/features/profiles/session'
import { ask } from '@/ui/pageActions'
import { run, report, notice } from '@/ui/feedback'
import { useRecords } from './records'
import { useKit } from './kit'
import {
  blankRequest,
  buildRequest,
  template,
  type Named,
  type Template,
  type Variable,
} from './httpModel'
import { jsonData, prettyJson } from './jsonModel'
import JsonTree from './JsonTree.vue'
import HttpPairs from './HttpPairs.vue'
import ToolPage from './ToolPage.vue'
import { secrets } from './secrets'
import { useSendText } from './toolText'

const sendText = useSendText()

interface ResponseData {
  status: string
  elapsed: number
  size: number
  body: string
  headers: string
}
const { l, copy, confirmRemove } = useKit()
const collections = useRecords<Named>('http_collections')
const environments = useRecords<Named>('http_environments')
const requests = useRecords<Template>('http_requests')
const variables = useRecords<Variable>('http_variables')
const profile = active.value!
const environment = ref('')
const currentEnv = computed(() =>
  environments.rows.value.find((e) => e.id === environment.value),
)
const params = computed(() =>
  variables.rows.value.filter((v) => v.parent === environment.value),
)
const draft = ref(blankRequest(''))

watchOnce(collections.ready, () => {
  draft.value.parent = collections.rows.value[0]?.id || ''
})
const tab = ref('params')
const output = ref('raw')
const user = ref('')
const password = ref('')
const response = ref<ResponseData>()
const failure = ref('')
const pending = ref('')
const {
  result: tree,
  start: parse,
  clear: clearTree,
} = useJob<ReturnType<typeof jsonData>>()
const isJson = computed(() => !!tree.value?.root)

watch(tree, (parsed) => {
  if (parsed?.root && output.value === 'raw') {
    output.value = 'format'
  }
})
const text = computed(() => {
  const r = response.value

  return !r
    ? ''
    : output.value === 'headers'
      ? r.headers
      : output.value === 'format' && isJson.value
        ? prettyJson(r.body)
        : r.body
})
const variable = ref({ name: '', value: '', secret: true, id: '' })

function selectEnv(id: string) {
  environment.value = id
  variable.value = { name: '', value: '', secret: true, id: '' }
}

function nameItem(kind: 'collection' | 'environment', item?: Named) {
  ask({
    title: l(kind),
    text: item?.name || '',
    confirm: l('save'),
    async submit(name) {
      const row = { name, id: item?.id || crypto.randomUUID() }

      if (kind === 'collection') {
        await collections.save(row)
        draft.value.parent = row.id
      } else {
        await environments.save(row)
        selectEnv(row.id)
      }
    },
  })
}

function removeItem(kind: 'collection' | 'environment', id: string) {
  confirmRemove(async () => {
    if (kind === 'collection') {
      await collections.remove(id)
      await requests.reload()

      if (
        draft.value.parent === id ||
        !requests.rows.value.some((r) => r.id === draft.value.id)
      ) {
        open()
      }
    } else {
      await environments.remove(id)

      for (const v of params.value) {
        secrets.delete(v.id)
      }

      await variables.reload()
      selectEnv('')
    }
  })
}

function setVariable() {
  return run(async () => {
    const { name, secret, value, id } = variable.value
    const key = id || crypto.randomUUID()

    if (
      !/^[a-zA-Z0-9._-]+$/.test(name) ||
      params.value.some((v) => v.name === name && key !== v.id)
    ) {
      throw l('invalid')
    }

    await variables.save({
      id: key,
      name,
      parent: environment.value,
      secret,
      value: secret ? '' : value,
    })

    if (secret) {
      secrets.set(key, value)
    } else {
      secrets.delete(key)
    }

    selectEnv(environment.value)
  })
}

function removeVariable(id: string) {
  confirmRemove(async () => {
    await variables.remove(id)
    secrets.delete(id)
    selectEnv(environment.value)
  })
}

function open(item?: Template) {
  if (pending.value) {
    cancel().catch(report)
  }

  draft.value = item
    ? structuredClone(item)
    : blankRequest(collections.rows.value[0]?.id || '')
  user.value = item?.userRef ? '{{' + item.userRef + '}}' : ''
  password.value = item?.authRef ? '{{' + item.authRef + '}}' : ''
  failure.value = ''
  clearTree()
  response.value = undefined
  tab.value = 'params'
}

function save() {
  return run(async () => {
    let row

    try {
      row = template(draft.value, user.value, password.value)
    } catch {
      throw l('unsafe')
    }

    try {
      await requests.save(row)
    } catch (e) {
      if (e === 'unsafeTemplate') {
        throw l('unsafe')
      }

      throw e
    }

    draft.value.id = row.id
    notice.value = l('saved')
  })
}

function erase() {
  confirmRemove(async () => {
    await requests.remove(draft.value.id)
    open()
  })
}

async function cancel() {
  const id = pending.value

  if (!id) {
    return
  }

  pending.value = ''
  failure.value = 'cancelled'
  await invoke('cancel_http', { profile, id })
}

onBeforeUnmount(() => cancel().catch(report))

async function send() {
  const id = crypto.randomUUID()

  pending.value = id
  failure.value = ''
  response.value = undefined
  clearTree()

  try {
    const values = new Map<string, string>()

    for (const v of params.value) {
      const value = v.secret ? secrets.get(v.id) : v.value

      if (value !== undefined) {
        values.set(v.name, value)
      }
    }

    const request = await buildRequest(draft.value, values, user.value, password.value)

    if (id !== pending.value) {
      return
    }

    const data = await invoke<ResponseData>('send_http', { profile, id, request })

    if (id === pending.value && active.value === profile) {
      response.value = data
      output.value = 'raw'

      if (data.body.trim().length) {
        if (data.body.length < 64000) {
          tree.value = jsonData(data.body)
        } else if (/^\s*[[{]/.test(data.body)) {
          parse({ task: 'json', source: data.body }, 5000)
        }
      }
    }
  } catch (e) {
    if (pending.value === id) {
      const key = e instanceof Error ? e.message : String(e)

      failure.value = ['network', 'missing', 'timeout', 'cancelled', 'tooLarge'].includes(
        key,
      )
        ? key
        : 'invalid'
    }
  } finally {
    if (pending.value === id) {
      pending.value = ''
    }
  }
}

function duplicate() {
  draft.value.id = ''
  draft.value.name += ' (2)'
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button @click="open()">+ {{ l('request') }}</button>
    </template>
    <div class="line">
      <AppSelect
        v-model="environment"
        :aria-label="l('environment')"
        @change="selectEnv(environment)"
        :options="[
          { value: '', label: l('environment') + ' · ' + l('none') },
          ...environments.rows.value.map((e) => ({ value: e.id, label: e.name })),
        ]"
      />
      <button @click="nameItem('environment')">+ {{ l('environment') }}</button>
      <template v-if="currentEnv">
        <button @click="nameItem('environment', currentEnv)">{{ l('rename') }}</button>
        <button @click="removeItem('environment', currentEnv.id)">
          {{ l('remove') }}
        </button>
      </template>
    </div>
    <details @click="toggleDetails" v-if="environment" class="panel">
      <summary>{{ l('variables') }} · {{ params.length }}</summary>
      <div v-for="v in params" :key="v.id" class="line row">
        <b>{{ v.name }}</b>
        <span class="grow">
          {{ v.secret ? (secrets.has(v.id) ? '••••••' : l('empty')) : v.value }}
        </span>
        <button
          @click="
            variable = { ...v, value: v.secret ? secrets.get(v.id) || '' : v.value }
          "
        >
          {{ l('edit') }}
        </button>
        <button @click="removeVariable(v.id)">{{ l('remove') }}</button>
      </div>
      <form class="line mt-3" @submit.prevent="setVariable">
        <input v-model.trim="variable.name" placeholder="baseUrl" class="grow" required />
        <input
          v-model="variable.value"
          class="grow"
          :type="variable.secret ? 'password' : 'text'"
          :placeholder="l('value')"
          required
        />
        <label>
          <input v-model="variable.secret" type="checkbox" />
          {{ l('private') }}
        </label>
        <button>{{ l('saveEnvironment') }}</button>
      </form>
      <small>
        {{ l('variablesHint') }}
        <code v-pre>{{ baseUrl }}</code>
      </small>
    </details>
    <div class="columns aside-grid">
      <div class="stack">
        <h2>{{ l('collections') }}</h2>
        <button @click="nameItem('collection')">+ {{ l('collection') }}</button>
        <div class="stack" v-for="c in collections.rows.value" :key="c.id">
          <div class="line">
            <strong class="grow wrap">{{ c.name }}</strong>
            <button :title="l('rename')" @click="nameItem('collection', c)">✎</button>
            <button :title="l('remove')" @click="removeItem('collection', c.id)">
              ×
            </button>
          </div>
          <template v-for="r in requests.rows.value" :key="r.id">
            <button
              v-if="r.parent === c.id"
              :aria-pressed="draft.id === r.id"
              @click="open(r)"
            >
              {{ r.method }} · {{ r.name }}
            </button>
          </template>
        </div>
      </div>
      <div class="stack">
        <div class="panel">
          <div class="line">
            <AppSelect
              v-model="draft.method"
              aria-label="HTTP"
              :options="['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS']"
            />
            <input
              class="grow code"
              placeholder="https://"
              spellcheck="false"
              v-model.trim="draft.url"
              @keyup.enter="!pending && draft.url && send()"
            />
            <button v-if="pending" @click="cancel">{{ l('cancel') }}</button>
            <button v-else class="primary" :disabled="!draft.url" @click="send">
              {{ l('send') }}
            </button>
          </div>
          <div class="line">
            <button
              v-for="k in ['params', 'headers', 'auth', 'body']"
              :key="k"
              :aria-pressed="tab === k"
              @click="tab = k"
            >
              {{ l(k) }}
            </button>
          </div>
          <HttpPairs v-if="tab === 'params'" v-model="draft.params" />
          <HttpPairs v-if="tab === 'headers'" v-model="draft.headers" />
          <template v-if="tab === 'auth'">
            <AppSelect
              v-model="draft.auth"
              :aria-label="l('auth')"
              @change="user = password = ''"
              :options="[
                { value: 'none', label: l('none') },
                'Basic',
                'Bearer',
                'API Key',
              ]"
            />
            <input
              v-if="draft.auth === 'Basic'"
              v-model="user"
              :placeholder="l('username')"
            />
            <input
              v-if="draft.auth === 'API Key'"
              v-model="draft.keyName"
              :placeholder="l('key')"
            />
            <input
              v-if="draft.auth !== 'none'"
              v-model="password"
              type="password"
              autocomplete="off"
              :placeholder="l('private')"
            />
          </template>
          <template v-if="tab === 'body'">
            <AppSelect
              v-model="draft.mode"
              :aria-label="l('type')"
              :options="[
                { value: 'none', label: l('none') },
                'JSON',
                { value: 'raw', label: 'Raw' },
                { value: 'form', label: 'x-www-form-urlencoded' },
                { value: 'multipart', label: 'multipart/form-data' },
              ]"
            />
            <textarea
              v-if="['JSON', 'raw'].includes(draft.mode)"
              v-model="draft.body"
              class="code"
              rows="7"
              spellcheck="false"
            />
            <HttpPairs
              v-if="['form', 'multipart'].includes(draft.mode)"
              v-model="draft.fields"
              :files="draft.mode === 'multipart'"
            />
          </template>
          <div class="line form-line">
            <label>
              {{ l('limit') }}
              <input type="number" v-model="draft.timeout" min="1" max="600" />
            </label>
            <label class="grow">
              {{ l('collection') }}
              <AppSelect
                v-model="draft.parent"
                :options="[
                  { value: '', label: l('choose') },
                  ...collections.rows.value.map((c) => ({ value: c.id, label: c.name })),
                ]"
              />
            </label>
          </div>
          <div class="line">
            <input v-model.trim="draft.name" class="grow" :placeholder="l('name')" />
            <button :disabled="!draft.parent || !draft.name" @click="save">
              {{ l('save') }}
            </button>
            <template v-if="draft.id">
              <button @click="duplicate">
                {{ l('duplicate') }}
              </button>
              <button class="bad" @click="erase">{{ l('remove') }}</button>
            </template>
          </div>
          <small>{{ l('privacy') }}</small>
        </div>
        <p v-if="failure" class="bad">
          {{ l(failure) }}{{ failure === 'tooLarge' ? ' · 10 MiB' : '' }}
        </p>
        <div v-if="response" class="panel">
          <div class="line">
            <b>{{ response.status }}</b>
            <small>
              {{ response.elapsed }} {{ l('milliseconds') }} · {{ response.size }}
              {{ l('bytes') }}
            </small>
            <button @click="copy(text)">{{ l('copy') }}</button>
            <button @click="sendText('diff', text)">{{ l('diff') }}</button>
          </div>
          <div class="line">
            <button
              v-for="k in isJson
                ? ['format', 'tree', 'raw', 'headers']
                : ['raw', 'headers']"
              :key="k"
              :aria-pressed="output === k"
              @click="output = k"
            >
              {{ l(k) }}
            </button>
          </div>
          <JsonTree
            v-if="output === 'tree' && tree?.root"
            :source="response.body"
            :root="tree.root"
          />
          <pre v-else class="output code">{{ text }}</pre>
        </div>
      </div>
    </div>
  </ToolPage>
</template>
