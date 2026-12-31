<script setup lang="ts">
import { ref, watch } from 'vue'
import { ArrowUp, ArrowDown } from '@lucide/vue'
import type { LanguageSupport } from '@codemirror/language'
import { useKit } from './kit'
import type { compareText, DiffOptions } from './diffModel'
import { useJob } from './worker'
import DiffLine from './DiffLine.vue'

const props = defineProps<{ left: string; right: string; language?: LanguageSupport }>()
const options = defineModel<DiffOptions>({ required: true })
const { l } = useKit()
const unified = ref(false)
const { result, error, pending, start, clear } = useJob<ReturnType<typeof compareText>>()
const current = ref(-1)
const output = ref<HTMLElement>()

watch(
  [() => props.left, () => props.right, options],
  (_, __, cleanup) => {
    current.value = -1
    clear()

    if (props.left.length + props.right.length > 2000000) {
      error.value = 'tooLarge'

      return
    }

    if (!props.left && !props.right) {
      return
    }

    const timer = setTimeout(() => {
      start(
        { task: 'diff', left: props.left, right: props.right, options: options.value },
        5000,
      )
    }, 180)

    cleanup(() => clearTimeout(timer))
  },
  { deep: true, immediate: true },
)

function navigate(step: number) {
  const hunks = result.value?.hunks

  if (!hunks?.length) {
    return
  }

  current.value =
    current.value < 0
      ? step === 1
        ? 0
        : hunks.length - 1
      : (current.value + step + hunks.length) % hunks.length
  output.value?.children[hunks[current.value]]?.scrollIntoView({ block: 'center' })
}
</script>

<template>
  <p v-if="pending" class="hint" role="status">…</p>
  <div v-if="error" class="line bad">
    {{ l(error) }}
    <button v-if="error === 'diffJsonError'" @click="options.json = false">
      {{ l('text') }}
    </button>
  </div>
  <div v-if="result" class="panel">
    <div class="line">
      <button :aria-pressed="!unified" @click="unified = false">
        {{ l('columnsMode') }}
      </button>
      <button :aria-pressed="unified" @click="unified = true">
        {{ l('unifiedMode') }}
      </button>
      <span class="grow number" aria-live="polite">
        {{ result.hunks.length ? $t('kit.diffStats', result) : l('identical') }}
      </span>
      <template v-if="result.hunks.length">
        <button :aria-label="l('prevChange')" @click="navigate(-1)">
          <ArrowUp :size="16" />
        </button>
        {{ current + 1 }} / {{ result.hunks.length }}
        <button :aria-label="l('nextChange')" @click="navigate(1)">
          <ArrowDown :size="16" />
        </button>
      </template>
    </div>
    <div ref="output" class="changes code" :class="{ unified }">
      <div
        v-for="(row, i) in result.rows"
        :key="i"
        class="pair"
        :class="{ changed: row.changed, selected: result.hunks[current] === i }"
      >
        <DiffLine
          v-if="row.left"
          :side="row.left"
          :language="language"
          :sign="row.changed ? '−' : ' '"
          class="before"
        />
        <DiffLine
          v-if="row.right && (!unified || row.changed)"
          :side="row.right"
          :language="language"
          :sign="row.changed ? '+' : ' '"
          class="after"
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.changes {
  user-select: text;
  max-height: 62vh;
  overflow: auto;
}
.pair {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.unified .pair {
  display: block;
}
.after {
  grid-column: 2;
  border-left: 1px solid var(--border);
}
.changed .before {
  background: #e94b551c;
  --edit: #ef444452;
}
.changed .after {
  background: #22b97a20;
  --edit: #16be7352;
}
.selected {
  outline: 2px solid var(--ring);
  outline-offset: -2px;
}
</style>
