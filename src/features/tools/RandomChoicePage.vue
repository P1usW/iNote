<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { animate } from '@/ui/motion'
import { parseRows } from '@/features/editors/studio/tableModel'
import { draw, participants, splitTeams } from './randomModel'
import ToolPage from './ToolPage.vue'
import { useKit } from './kit'
import { incomingTeams } from './teamTransfer'
import { active } from '../profiles/session'
import { personalRoute } from '@/navigation'
import { useRouter } from 'vue-router'

const router = useRouter()

function transfer() {
  incomingTeams.value = {
    profile: active.value!,
    groups: result.value.map((g) => [...g]),
  }

  return router.push({ ...personalRoute('tournaments'), query: { teams: '1' } })
}

const { l, copy } = useKit()
const modes = ['wheel', 'drawList', 'integers', 'shuffleList', 'teams'] as const
const mode = ref<(typeof modes)[number]>('wheel')
const input = ref('')
const count = ref(1)
const low = ref(1)
const high = ref(100)
const bySize = ref(false)
const teamCount = ref(2)
const repeat = ref(false)
const exclude = ref(false)
const excluded = ref<string[]>([])
const instant = ref(false)
const busy = ref(false)
const wheel = ref<HTMLElement>()
const turn = ref(0)
const lastWheel = ref<string[]>()
const result = ref<string[][]>([])
const captains = ref<number[]>([])
const entries = computed(() => participants(input.value))
const numeric = computed(() => mode.value === 'integers')
const selection = computed(() => mode.value === 'wheel' || mode.value === 'drawList')
const pool = computed(() => {
  const used = new Set(exclude.value ? excluded.value : [])

  return selection.value
    ? entries.value.unique.filter((n) => !used.has(n))
    : entries.value.names
})
const size = computed(() =>
  numeric.value ? high.value - low.value + 1 : pool.value.length,
)
const amount = computed(() =>
  mode.value === 'drawList' || numeric.value ? count.value : 1,
)
const allowRepeat = computed(() => mode.value !== 'wheel' && repeat.value)
const valid = computed(
  () =>
    size.value > 0 &&
    size.value <= 4294967296 &&
    Number.isInteger(amount.value) &&
    amount.value > 0 &&
    amount.value <= 10000 &&
    (!numeric.value ||
      (Number.isSafeInteger(low.value) && Number.isSafeInteger(high.value))) &&
    (mode.value !== 'teams' ||
      (Number.isInteger(teamCount.value) &&
        teamCount.value >= 1 &&
        (bySize.value || teamCount.value <= size.value))),
)
const short = computed(() => !allowRepeat.value && amount.value > size.value)
// Keep the winning sector under the pointer until the next draw.
const sectors = computed(() => lastWheel.value ?? pool.value)
const gradient = computed(() =>
  sectors.value.length
    ? 'conic-gradient(' +
      sectors.value
        .map(
          (_, i) =>
            'hsl(' +
            ((i * 137 + 158) % 360) +
            ' 51% 42%) ' +
            (i * 100) / sectors.value.length +
            '% ' +
            ((i + 1) * 100) / sectors.value.length +
            '%',
        )
        .join(',') +
      ')'
    : 'var(--muted)',
)
const output = computed(() =>
  result.value
    .map((group, i) => {
      const title = mode.value === 'teams' ? l('team') + ' ' + (i + 1) + '\n' : ''

      return (
        title +
        group.map((name, j) => name + (captains.value[i] === j ? ' ★' : '')).join('\n')
      )
    })
    .join('\n\n'),
)

watch([mode, input, low, high, exclude], reset)
watch([bySize, teamCount, count, repeat], () => {
  result.value = []
  captains.value = []
})

function reset() {
  lastWheel.value = undefined
  excluded.value = []
  result.value = []
  captains.value = []
  turn.value = 0
}

function paste(e: ClipboardEvent) {
  const text = e.clipboardData?.getData('text/plain')
  const target = e.target as HTMLTextAreaElement

  if (text?.includes('\t')) {
    try {
      const names = parseRows(text, '\t')
        .map((row) => row[0])
        .join('\n')

      e.preventDefault()
      target.setRangeText(names, target.selectionStart, target.selectionEnd, 'end')
      input.value = target.value
    } catch {
      return
    }
  }
}

async function run() {
  if (!valid.value || short.value || busy.value) {
    return
  }

  result.value = []
  captains.value = []

  if (mode.value === 'teams') {
    result.value = splitTeams(pool.value, teamCount.value, bySize.value)

    return
  }

  const picked = draw(
    size.value,
    mode.value === 'shuffleList' ? size.value : amount.value,
    mode.value !== 'shuffleList' && allowRepeat.value,
  )
  const winners = picked.map((i) =>
    numeric.value ? String(low.value + i) : pool.value[i],
  )

  if (mode.value === 'wheel' && wheel.value) {
    lastWheel.value = pool.value
    busy.value = true
    const from = turn.value

    turn.value =
      (Math.ceil(from / 360) + 5) * 360 - ((picked[0] + 0.5) * 360) / size.value

    if (!instant.value) {
      await animate(
        wheel.value,
        [
          { transform: 'rotate(' + from + 'deg)' },
          { transform: 'rotate(' + turn.value + 'deg)' },
        ],
        1800,
      )
    }

    busy.value = false
  }

  result.value = [winners]

  if (selection.value && exclude.value) {
    excluded.value.push(...winners)
  }
}

function captain(i: number) {
  const team = result.value[i]

  captains.value[i] = draw(team.length, 1)[0]
}
</script>

<template>
  <ToolPage>
    <div class="line">
      <button
        v-for="key in modes"
        :key="key"
        :disabled="busy"
        :aria-pressed="mode === key"
        @click="mode = key"
      >
        {{ l(key) }}
      </button>
    </div>
    <div class="columns">
      <fieldset class="panel" :disabled="busy">
        <template v-if="!numeric">
          <textarea
            v-model="input"
            rows="9"
            :placeholder="l('onePerLine')"
            :aria-label="l('onePerLine')"
            @paste="paste"
          />
          <span>
            {{ l('participants') }} · {{ entries.names.length }}
            <span v-if="selection">· {{ l('eligible') }} {{ size }}</span>
          </span>
          <small v-if="entries.duplicates.length">
            {{ l('duplicates') }} · {{ entries.duplicates.join(', ') }}
          </small>
        </template>
        <div v-else class="fields">
          <label>
            {{ l('lower') }}
            <input type="number" v-model.number="low" />
          </label>
          <label>
            {{ l('upper') }}
            <input type="number" v-model.number="high" />
          </label>
        </div>
        <template v-if="numeric || mode === 'drawList'">
          <label>
            {{ l('amount') }}
            <input type="number" min="1" max="10000" v-model.number="count" />
          </label>
          <label>
            <input type="checkbox" v-model="repeat" />
            {{ l('allowRepeats') }}
          </label>
        </template>
        <template v-if="selection">
          <label>
            <input type="checkbox" v-model="exclude" />
            {{ l('excludeDrawn') }}
          </label>
          <button v-if="excluded.length" @click="reset">{{ l('restorePool') }}</button>
        </template>
        <label v-if="mode === 'wheel'">
          <input v-model="instant" type="checkbox" />
          {{ l('instantDraw') }}
        </label>
        <template v-if="mode === 'teams'">
          <label>
            <input v-model="bySize" type="checkbox" />
            {{ l('bySize') }}
          </label>
          <label>
            {{ l(bySize ? 'groupSize' : 'teamCount') }}
            <input v-model.number="teamCount" type="number" min="1" />
          </label>
        </template>
        <p v-if="!valid && (numeric || pool.length)" class="bad">{{ l('invalid') }}</p>
        <div v-else-if="short && size > 0" class="line">
          {{ l('notEnough') }}
          <button @click="count = size">{{ l('amount') }} · {{ size }}</button>
          <button @click="repeat = true">{{ l('allowRepeats') }}</button>
        </div>
        <button class="primary" :disabled="!valid || short" @click="run">
          {{ l('drawNow') }}
        </button>
      </fieldset>
      <div class="panel">
        <div v-if="mode === 'wheel'" class="wheel">
          <div
            class="disc"
            ref="wheel"
            :style="{ background: gradient, transform: 'rotate(' + turn + 'deg)' }"
          >
            <template v-if="sectors.length <= 24">
              <span
                v-for="(name, i) in sectors"
                :key="name"
                :style="{
                  transform:
                    'rotate(' + (((i + 0.5) * 360) / sectors.length - 90) + 'deg)',
                }"
              >
                {{ name }}
              </span>
            </template>
          </div>
          <strong>{{ sectors.length }}</strong>
        </div>
        <div class="line">
          <h2 class="grow">{{ l('result') }}</h2>
          <button
            v-if="mode === 'teams' && result.length"
            :disabled="result.length > 256"
            @click="transfer"
          >
            {{ l('tournaments') }}
            <span v-if="result.length > 256">({{ result.length }} / 256)</span>
          </button>
          <button :disabled="!output" @click="copy(output)">{{ l('copy') }}</button>
        </div>
        <div v-for="(group, i) in result" :key="i" aria-live="polite">
          <div v-if="mode === 'teams'" class="line">
            <b class="grow">{{ l('team') }} {{ i + 1 }} · {{ group.length }}</b>
            <button @click="captain(i)">★ {{ l('captain') }}</button>
          </div>
          <p v-for="(name, j) in group" :key="j" class="row">
            {{ name }} {{ captains[i] === j ? '★' : '' }}
          </p>
        </div>
      </div>
    </div>
  </ToolPage>
</template>

<style scoped>
.wheel {
  position: relative;
  width: min(100%, 310px);
  aspect-ratio: 1;
  margin: 10px auto;
  display: grid;
  place-items: center;
}
.wheel::after {
  content: '';
  position: absolute;
  top: -9px;
  border: 12px solid transparent;
  border-top: 23px solid var(--foreground);
}
.disc {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  box-shadow: 0 0 0 4px var(--border);
}
.disc span {
  position: absolute;
  top: calc(50% - 9px);
  left: 50%;
  width: 48%;
  text-align: right;
  color: white;
  transform-origin: left center;
  font-size: 12px;
  line-height: 18px;
  text-overflow: ellipsis;
  overflow: hidden;
  white-space: nowrap;
  padding-left: 14%;
}
.wheel strong {
  z-index: 1;
  background: var(--card);
  border-radius: 50%;
  min-width: 19%;
  aspect-ratio: 1;
  display: grid;
  place-items: center;
}
</style>
