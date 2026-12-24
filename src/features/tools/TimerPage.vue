<script setup lang="ts">
import { ref, computed } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import {
  clocks,
  duration,
  remaining,
  total,
  prefs,
  done,
  laps,
  lap,
  toggle,
  reset,
  playMelody,
  type Mode,
} from './clocks'
import { displayTime } from './clockModel'
import { useKit } from './kit'
import ToolPage from './ToolPage.vue'
import ToolRange from './ToolRange.vue'

const { l, copy } = useKit()
const route = useRoute()
const router = useRouter()
const mode = computed<Mode>(() => (route.query.mode === 'watch' ? 'watch' : 'countdown'))
const timer = computed(() => mode.value === 'countdown')
const clock = computed(() => clocks[mode.value])
const running = computed(() => clock.value.started !== null)
const idle = computed(() => !running.value && !clock.value.elapsed)
const fields = ref(displayTime(duration.value).split(':').map(Number))

function copyLaps() {
  copy(
    [
      [l('lap'), 'Δ', l('total')].join('\t'),
      ...laps.value.map((value, i) =>
        [
          i + 1,
          displayTime(value - (laps.value[i - 1] || 0), true),
          displayTime(value, true),
        ].join('\t'),
      ),
    ].join('\n'),
  )
}

function preset(n: number) {
  duration.value = n * 60000
  fields.value = displayTime(duration.value).split(':').map(Number)
}

function change() {
  const [h, m, s] = fields.value

  duration.value = fields.value.every(
    (v, i) => Number.isInteger(v) && v >= 0 && v <= (i ? 59 : 99),
  )
    ? (h * 3600 + m * 60 + s) * 1000
    : 0
}
</script>

<template>
  <ToolPage>
    <div class="line">
      <button
        v-for="tab in ['countdown', 'watch']"
        :key="tab"
        :aria-pressed="mode === tab"
        @click="router.replace({ query: { mode: tab } })"
      >
        {{ l(tab) }}
      </button>
    </div>
    <div class="columns">
      <div class="panel items-center">
        <div
          class="dial"
          :style="{
            '--progress':
              (timer ? remaining / (duration || 1) : (total % 60000) / 60000) * 360 +
              'deg',
          }"
        >
          <div class="number">
            {{ timer ? displayTime(remaining) : displayTime(total, true) }}
          </div>
        </div>
        <p v-if="timer && done">{{ l('finished') }}</p>
        <div class="line">
          <button class="primary" :disabled="timer && !duration" @click="toggle(mode)">
            {{
              l(running ? 'pause' : timer && done ? 'again' : idle ? 'start' : 'resume')
            }}
          </button>
          <button v-if="!timer" :disabled="!running" @click="lap">{{ l('lap') }}</button>
          <button :disabled="idle" @click="reset(mode)">{{ l('reset') }}</button>
        </div>
      </div>
      <div class="stack">
        <div v-if="timer" class="panel">
          <div class="line form-line">
            <label
              class="flex-1"
              v-for="(key, i) in ['hours', 'minutes', 'seconds']"
              :key="key"
            >
              {{ l(key) }}
              <input
                type="number"
                min="0"
                :max="i ? 59 : 99"
                :disabled="!idle"
                v-model="fields[i]"
                @input="change"
              />
            </label>
          </div>
          <div class="line">
            <button
              v-for="n in [1, 5, 10, 15, 25, 30, 60]"
              :key="n"
              :disabled="!idle"
              @click="preset(n)"
            >
              {{ n }} min
            </button>
          </div>
          <label>
            <input type="checkbox" v-model="prefs.sound" />
            {{ l('sound') }}
          </label>
          <div v-if="prefs.sound" class="line form-line">
            <label class="grow">
              {{ l('loudness') }}
              <ToolRange :min="0" :max="1" :step="0.05" v-model="prefs.volume" />
            </label>
            <button @click="playMelody">{{ l('test') }}</button>
          </div>
        </div>
        <div class="panel">
          <label>
            <input type="checkbox" v-model="prefs[timer ? 'showTimer' : 'showWatch']" />
            {{ l('widget') }}
          </label>
          <label>
            <input
              type="checkbox"
              v-model="prefs[timer ? 'desktopTimer' : 'desktopWatch']"
            />
            {{ l('desktopWidget') }}
          </label>
        </div>
        <div v-if="!timer && laps.length" class="panel">
          <button type="button" @click="copyLaps">{{ l('copy') }}</button>
          <div class="line row justify-between">
            <b>{{ l('lap') }}</b>
            <b>Δ</b>
            <b>{{ l('total') }}</b>
          </div>
          <div v-for="i in laps.length" :key="i" class="number line justify-between">
            <span>{{ laps.length - i + 1 }}</span>
            <span>
              {{
                displayTime(
                  laps[laps.length - i] - (laps[laps.length - i - 1] || 0),
                  true,
                )
              }}
            </span>
            <span>{{ displayTime(laps[laps.length - i], true) }}</span>
          </div>
        </div>
      </div>
    </div>
  </ToolPage>
</template>

<style scoped>
.dial {
  --progress: 0deg;
  display: grid;
  place-items: center;
  aspect-ratio: 1;
  width: min(100%, 290px);
  border-radius: 50%;
  background: conic-gradient(#4fab89 var(--progress), var(--muted) 0);
  padding: 10px;
  container-type: inline-size;
}
.dial div {
  width: 100%;
  height: 100%;
  background: var(--card);
  border-radius: 50%;
  display: grid;
  place-items: center;
  font-size: 15cqw;
}
</style>
