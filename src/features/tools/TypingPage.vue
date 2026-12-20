<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref, watch } from 'vue'
import { useIntervalFn } from '@vueuse/core'
import { words as w, i18n } from '@/i18n'
import { useKit } from './kit'
import { report, run } from '@/ui/feedback'
import { typingScore } from './activityModel'
import { useRecords } from './records'
import ToolPage from './ToolPage.vue'

const text = {
  ru: 'Утром город просыпается медленно. Первые лучи солнца ложатся на крыши домов. На пустой площади открывается маленькая пекарня. С улицы доносится звон трамвая. По дороге к реке я замечаю старый мост и тень от дерева на воде.',
  en: 'The first light of dawn rests on the rooftops. A small bakery opens on the quiet square. Somewhere in the distance a tram rings its bell. On the way to the river I notice an old bridge and the shadow of a tree on the water.',
}
const layouts = {
  ru: ['йцукенгшщзхъ', 'фывапролджэ', 'ячсмитьбю.'],
  en: ['qwertyuiop', 'asdfghjkl', 'zxcvbnm,.'],
}

type Result = {
  id: string
  lang: string
  at: number
  accuracy: number
  speed: number
  seconds: number
  errors: Record<string, number>
  graph: number[]
}
type Prefs = {
  id: string
  lang: 'ru' | 'en'
  mode: 'duration' | 'words' | 'custom'
  length: number
  count: number
  keys: boolean
  textRu?: string
  textEn?: string
}
type Passage = { id: string; lang: Prefs['lang']; name: string; body: string }
const passages = useRecords<Passage>('typing_texts')
const { confirmRemove } = useKit()
const results = useRecords<Result>('typing_results')
const prefs = useRecords<Prefs>('typing_preferences')
const config = ref<Prefs>({
  id: 'prefs',
  lang: i18n.global.locale.value === 'ru' ? 'ru' : 'en',
  mode: 'duration',
  length: 60,
  count: 25,
  keys: true,
})
const draft = ref<Passage>()
const temporary = ref<Passage>()
const ready = computed(() => prefs.ready.value && passages.ready.value)
const textKey = computed(() => (config.value.lang === 'ru' ? 'textRu' : 'textEn'))
const available = computed(() =>
  passages.rows.value.filter((p) => p.lang === config.value.lang),
)
const selected = computed(() =>
  available.value.find((p) => p.id === config.value[textKey.value]),
)
const sample = computed(() => {
  const language = config.value.lang
  const oneTime = temporary.value?.lang === language ? temporary.value.body : undefined

  return (oneTime ?? selected.value?.body ?? text[language]).trim().replace(/\s+/g, ' ')
})

function choose(id: string) {
  temporary.value = undefined
  config.value[textKey.value] = id

  return prefs.save(config.value).catch(report)
}

function newText() {
  draft.value = { id: crypto.randomUUID(), lang: config.value.lang, name: '', body: '' }
}

watch(
  () => config.value.lang,
  () => {
    temporary.value = undefined
  },
)

function saveText() {
  const current = draft.value

  if (!current?.body.trim()) {
    return
  }

  return run(async () => {
    const name =
      current.name.trim() || current.body.trim().replace(/\s+/g, ' ').slice(0, 60)

    await passages.save({ ...current, name })
    draft.value = undefined
    await choose(current.id)
  })
}

function removeText() {
  const passage = selected.value

  if (passage) {
    confirmRemove(async () => {
      await passages.remove(passage.id)
      await choose('')
    })
  }
}

function practiceOnce() {
  temporary.value = draft.value
  draft.value = undefined
  config.value.mode = 'custom'
}

const source = ref('')
const typed = ref('')
const input = ref<HTMLInputElement>()
const start = ref(0)
const seconds = ref(0)
const attempts = ref(0)
const errors = ref<Record<string, number>>({})
const graph = ref<number[]>([])
const result = ref<Result>()
const page = ref<'practice' | 'history'>('practice')
const mistakes = computed(() => Object.values(errors.value).reduce((a, b) => a + b, 0))
const score = computed(() =>
  typingScore(
    typed.value.split('').filter((v, i) => v === source.value[i]).length,
    mistakes.value,
    attempts.value,
    seconds.value,
  ),
)
const history = computed(() =>
  results.rows.value.filter((a) => a.lang === config.value.lang),
)
const best = computed(() => history.value.reduce((n, r) => Math.max(n, r.speed), 0))
const weak = computed(() => {
  const map = new Map<string, number>()

  for (const row of history.value) {
    for (const [k, v] of Object.entries(row.errors)) {
      map.set(k, (map.get(k) ?? 0) + v)
    }
  }

  return [...map.entries()].sort((a, b) => b[1] - a[1]).slice(0, 8)
})
const offset = computed(() => Math.max(0, typed.value.length - 35))

watch(prefs.ready, () => {
  if (prefs.rows.value[0]) {
    config.value = { ...prefs.rows.value[0] }
  }
})

function reset() {
  const p = config.value
  const body = sample.value
  const pool = body.toLowerCase().replace(/[.,]/g, '').split(' ').filter(Boolean)

  source.value =
    p.mode === 'custom'
      ? body
      : p.mode === 'duration'
        ? (body + ' ').repeat(Math.max(1, Math.ceil(4200 / (body.length + 1))))
        : Array.from(
            { length: p.count },
            () => pool[Math.floor(Math.random() * pool.length)] ?? body,
          ).join(' ')
  typed.value = ''
  result.value = undefined
  start.value = 0
  attempts.value = 0
  seconds.value = 0
  errors.value = {}
  graph.value = []
}

watch([config, sample], reset, { deep: true, immediate: true })

function tick() {
  if (!start.value) {
    return
  }

  seconds.value = (performance.now() - start.value) / 1000

  if (seconds.value >= graph.value.length + 1) {
    graph.value.push(score.value.speed)
  }

  if (config.value.mode === 'duration' && seconds.value >= config.value.length) {
    return finish()
  }
}

useIntervalFn(tick, 100)

function finish() {
  if (!start.value) {
    return
  }

  const row = {
    ...score.value,
    id: crypto.randomUUID(),
    at: Date.now(),
    seconds: Math.max(1, Math.round(seconds.value)),
    lang: config.value.lang,
    errors: errors.value,
    graph: [...graph.value, score.value.speed],
  }

  start.value = 0
  result.value = row

  return results.save(row).catch(report)
}

function type(e: Event) {
  const field = e.target as HTMLInputElement
  const next = field.value

  if (!next.startsWith(typed.value) && !typed.value.startsWith(next)) {
    field.value = typed.value

    return
  }

  if (!start.value) {
    start.value = performance.now()
    prefs.save(config.value).catch(report)
  }

  tick()

  if (result.value) {
    return
  }

  for (let i = typed.value.length; i < next.length; i++) {
    attempts.value++
    const key = source.value[i]

    if (next[i] !== key) {
      errors.value[key] = (errors.value[key] ?? 0) + 1
    }
  }

  typed.value = next

  if (next.length === source.value.length) {
    return finish()
  }
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button
        :disabled="!!start || !!draft"
        @click="page = page === 'practice' ? 'history' : 'practice'"
      >
        {{ page === 'practice' ? w.history : w.practice }}
      </button>
    </template>
    <div class="line">
      <AppSelect
        v-model="config.lang"
        :aria-label="w.language"
        :disabled="!!start || !!draft || !ready"
        :options="[
          { value: 'ru', label: 'Русский' },
          { value: 'en', label: 'English' },
        ]"
      />
      <template v-if="page === 'practice'">
        <AppSelect
          v-model="config.mode"
          :disabled="!!start"
          :options="
            (['duration', 'words', 'custom'] as const).map((value) => ({
              value,
              label: w[value],
            }))
          "
        />
        <AppSelect
          v-if="config.mode === 'duration'"
          v-model="config.length"
          :disabled="!!start"
          :options="
            [15, 30, 60, 120].map((value) => ({
              value,
              label: value + ' ' + $t('kit.seconds'),
            }))
          "
        />
        <AppSelect
          v-if="config.mode === 'words'"
          v-model="config.count"
          :disabled="!!start"
          :options="[10, 25, 50, 100]"
        />
        <label>
          <input v-model="config.keys" type="checkbox" :disabled="!!start" />
          {{ w.keys }}
        </label>
      </template>
      <strong class="ml-auto">{{ w.record }} · {{ best }} {{ w.speed }}</strong>
    </div>
    <template v-if="page === 'practice'">
      <div v-if="!draft" class="line">
        <label for="typing-text">{{ w.text }}</label>
        <AppSelect
          id="typing-text"
          class="passage"
          :model-value="
            temporary?.lang === config.lang ? 'temporary' : (selected?.id ?? '')
          "
          :disabled="!!start || !ready"
          @change="choose($event)"
          :options="[
            { value: '', label: w.builtInText },
            ...(temporary?.lang === config.lang
              ? [{ value: 'temporary', label: w.once }]
              : []),
            ...available.map((p) => ({ value: p.id, label: p.name })),
          ]"
        />
        <button :disabled="!!start || !ready" @click="newText">+ {{ w.addText }}</button>
        <button v-if="selected && !temporary" :disabled="!!start" @click="removeText">
          {{ w.remove }}
        </button>
      </div>
      <form v-else class="panel" @submit.prevent="saveText">
        <input
          v-model="draft.name"
          :placeholder="w.name"
          :aria-label="w.name"
          maxlength="120"
        />
        <textarea
          v-model="draft.body"
          :aria-label="w.custom"
          :placeholder="w.custom"
          rows="6"
          required
        />
        <div class="line">
          <button type="submit" class="primary" :disabled="!draft.body.trim()">
            {{ w.save }}
          </button>
          <button type="button" :disabled="!draft.body.trim()" @click="practiceOnce">
            {{ w.once }}
          </button>
          <button type="button" @click="draft = undefined">{{ w.cancel }}</button>
        </div>
      </form>
      <section v-if="!draft" class="panel">
        <div class="line">
          <strong>{{ result?.speed ?? score.speed }} {{ w.speed }}</strong>
          <span>{{ Math.round((result?.speed ?? score.speed) / 5) }} {{ w.wpm }}</span>
          <span>{{ w.accuracy }} · {{ score.accuracy }}%</span>
          <span>{{ w.errors }} · {{ mistakes }}</span>
          <strong class="ml-auto">
            {{
              config.mode === 'duration'
                ? Math.max(0, config.length - Math.floor(seconds))
                : Math.floor(seconds)
            }}
            {{ $t('kit.seconds') }}
          </strong>
        </div>
        <template v-if="!result">
          <p class="sample" @click="input?.focus()">
            <span
              v-for="(ch, i) in source.slice(offset, offset + 160).split('')"
              :key="i + offset"
              :class="
                i + offset === typed.length
                  ? 'next'
                  : i + offset < typed.length
                    ? typed[i + offset] === ch
                      ? 'ok'
                      : 'wrong'
                    : ''
              "
            >
              {{ ch }}
            </span>
          </p>
          <input
            ref="input"
            :value="typed"
            :disabled="!source || !ready"
            :maxlength="source.length"
            :placeholder="w.typeHere"
            autocomplete="off"
            spellcheck="false"
            autocapitalize="off"
            @input="type"
            @paste.prevent
            @drop.prevent
          />
          <div v-if="config.keys" class="keys">
            <div v-for="line in layouts[config.lang]" :key="line">
              <kbd
                v-for="k in line.split('')"
                :key="k"
                :class="{ next: k === source[typed.length]?.toLowerCase() }"
              >
                {{ k }}
              </kbd>
            </div>
            <kbd :class="{ next: source[typed.length] === ' ' }">␣</kbd>
          </div>
          <button v-if="start" @click="finish">{{ w.stop }}</button>
        </template>
        <template v-else>
          <h2>{{ w.last }}</h2>
          <svg viewBox="0 0 600 100" style="max-height: 160px">
            <polyline
              fill="none"
              stroke="#42967c"
              stroke-width="2.5"
              :points="
                result.graph
                  .map((s, i) =>
                    [
                      (i * 600) / Math.max(1, result!.graph.length - 1),
                      97 - (92 * s) / Math.max(1, ...result!.graph),
                    ].join(','),
                  )
                  .join(' ')
              "
            />
          </svg>
          <button class="primary" @click="reset">{{ w.again }}</button>
        </template>
      </section>
    </template>
    <section v-else class="panel">
      <h2>{{ w.weak }}</h2>
      <div class="line">
        <kbd v-for="[key, n] in weak" :key="key">
          {{ key === ' ' ? '␣' : key }} · {{ n }}
        </kbd>
      </div>
      <small v-if="!history.length">{{ w.empty }}</small>
      <div v-for="r in history" :key="r.id" class="line">
        {{ new Date(r.at).toLocaleString() }}
        <strong>{{ r.speed }} {{ w.speed }}</strong>
        {{ r.accuracy }}% · {{ r.seconds }} {{ $t('kit.seconds') }}
      </div>
    </section>
  </ToolPage>
</template>

<style scoped>
.passage {
  min-width: 0;
  flex: 1 1 180px;
  max-width: 100%;
  text-overflow: ellipsis;
}
.sample {
  font:
    clamp(18px, 2.4vw, 27px)/1.7 Consolas,
    monospace;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  color: var(--muted-foreground);
  cursor: text;
}
.ok {
  color: #29956d;
}
.wrong {
  background: #f5444430;
  color: #e14545;
}
.keys {
  text-align: center;
  margin: 15px 0;
}
kbd {
  display: inline-block;
  padding: 7px;
  min-width: clamp(20px, 3vw, 44px);
  margin: 2px;
  border-radius: 6px;
  border: 1px solid var(--border);
  background: var(--muted);
}
.next {
  background: var(--primary);
  color: var(--primary-foreground);
  border-radius: 4px;
}
</style>
