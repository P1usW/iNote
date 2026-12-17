<script setup lang="ts">
import { ref, computed } from 'vue'
import { useEventListener } from '@vueuse/core'
import { run } from '@/ui/feedback'
import { useRecords } from './records'
import { useKit } from './kit'
import { review } from './lifeModel'
import ToolPage from './ToolPage.vue'

interface Deck {
  id: string
  name: string
  from: string
  to: string
}
interface Card {
  id: string
  parent: string
  front: string
  back: string
}
const { l, confirmRemove } = useKit()
const decks = useRecords<Deck>('language_decks')
const words = useRecords<Card>('language_cards')
const id = ref('')
const selected = computed(
  () => decks.rows.value.find((d) => d.id === id.value) || decks.rows.value[0],
)
const languages = [
  'English',
  'Русский',
  'Deutsch',
  'Français',
  'Español',
  'Italiano',
  'Português',
  '中文',
  '日本語',
  '한국어',
  'Türkçe',
  'Қазақша',
  'العربية',
  'Polski',
]
const editing = ref<Deck>()
const newId = () => crypto.randomUUID()
const word = ref({ id: '', front: '', back: '' })
const cards = computed(() =>
  words.rows.value.filter((c) => c.parent === selected.value?.id),
)
const reverse = ref(false)
const queue = ref<Card[]>([])
const practice = ref(false)
const visible = ref(false)
const repeats = ref(0)
const current = computed(() => queue.value[0])

function choose(key: string) {
  id.value = key
  editing.value = undefined
  word.value = { id: '', front: '', back: '' }
}

function saveDeck() {
  const data = editing.value

  if (data) {
    return run(async () => {
      await decks.save(data)
      choose(data.id)
    })
  }
}

function saveCard() {
  return run(async () => {
    await words.save({
      ...word.value,
      parent: selected.value.id,
      id: word.value.id || crypto.randomUUID(),
    })
    choose(selected.value.id)
  })
}

function deleteDeck() {
  confirmRemove(async () => {
    await decks.remove(selected.value.id)
    await words.reload()
    choose('')
  })
}

function start() {
  const shuffled = cards.value.slice()

  for (let i = shuffled.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1))

    ;[shuffled[i], shuffled[j]] = [shuffled[j], shuffled[i]]
  }

  queue.value = shuffled
  practice.value = true
  visible.value = false
  repeats.value = 0
}

function answer(again: boolean) {
  if (!visible.value || !current.value) {
    return
  }

  if (again) {
    repeats.value++
  }

  queue.value = review(queue.value, again)
  visible.value = false
}

useEventListener(window, 'keydown', (e) => {
  if (
    !practice.value ||
    !current.value ||
    e.repeat ||
    e.ctrlKey ||
    e.altKey ||
    e.metaKey
  ) {
    return
  }

  if (e.code === 'Space') {
    e.preventDefault()
    visible.value = true
  }

  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
    e.preventDefault()
    answer(e.key === 'ArrowLeft')
  }
})
</script>

<template>
  <ToolPage>
    <template v-if="practice">
      <div class="line">
        <h2 class="grow">{{ selected.name }}</h2>
        <button @click="practice = false">{{ l('finish') }}</button>
      </div>
      <progress class="w-full" :max="cards.length" :value="cards.length - queue.length" />
      <div class="panel items-center text-center">
        <template v-if="current">
          <small>
            {{ cards.length - queue.length + 1 }} / {{ cards.length }} ·
            {{ reverse ? selected.to : selected.from }}
          </small>
          <h1 class="my-8">{{ reverse ? current.back : current.front }}</h1>
          <button v-if="!visible" class="primary" @click="visible = true">
            {{ l('reveal') }} ␣
          </button>
          <template v-else>
            <h2 class="mb-6 wrap">{{ reverse ? current.front : current.back }}</h2>
            <div class="line">
              <button @click="answer(true)">← {{ l('again') }}</button>
              <button class="primary" @click="answer(false)">{{ l('known') }} →</button>
            </div>
          </template>
        </template>
        <h2 v-else>{{ l('finishedCards') }}</h2>
        <small>
          {{ l('known') }} · {{ cards.length - queue.length }} / {{ cards.length }} ·
          {{ l('repeats') }} · {{ repeats }}
        </small>
      </div>
    </template>
    <div v-else class="columns aside-grid">
      <div class="stack">
        <h2>{{ l('decks') }}</h2>
        <button
          v-for="d in decks.rows.value"
          :key="d.id"
          :aria-pressed="selected?.id === d.id"
          @click="choose(d.id)"
        >
          {{ d.name }}
        </button>
        <button
          @click="
            editing = {
              id: newId(),
              name: '',
              from: 'English',
              to: 'Русский',
            }
          "
        >
          + {{ l('deck') }}
        </button>
      </div>
      <form v-if="editing" class="panel" @submit.prevent="saveDeck">
        <label>
          {{ l('name') }}
          <input v-model.trim="editing.name" required />
        </label>
        <datalist id="languages">
          <option v-for="lang in languages" :key="lang">{{ lang }}</option>
        </datalist>
        <label>
          {{ l('from') }}
          <input v-model.trim="editing.from" list="languages" required />
        </label>
        <label>
          {{ l('to') }}
          <input v-model.trim="editing.to" list="languages" required />
        </label>
        <div class="line">
          <button
            class="primary"
            :disabled="
              !editing.name || !editing.from || !editing.to || editing.from === editing.to
            "
          >
            {{ l('save') }}
          </button>
          <button type="button" @click="editing = undefined">{{ l('cancel') }}</button>
        </div>
      </form>
      <div v-else-if="selected" class="stack">
        <div class="line">
          <h2 class="grow wrap">{{ selected.name }} · {{ cards.length }}</h2>
          <button @click="editing = { ...selected }">{{ l('edit') }}</button>
          <button class="bad" @click="deleteDeck">{{ l('remove') }}</button>
        </div>
        <div class="line">
          <button @click="reverse = !reverse">
            ⇄ {{ reverse ? selected.to : selected.from }} →
            {{ reverse ? selected.from : selected.to }}
          </button>
          <button class="primary" :disabled="!cards.length" @click="start">
            {{ l('practice') }}
          </button>
        </div>
        <form class="panel" @submit.prevent="saveCard">
          <div class="fields">
            <label>
              {{ selected.from }}
              <input v-model.trim="word.front" required :placeholder="l('front')" />
            </label>
            <label>
              {{ selected.to }}
              <input v-model.trim="word.back" required :placeholder="l('back')" />
            </label>
          </div>
          <div class="line">
            <button :disabled="!word.front || !word.back">
              {{ l(word.id ? 'save' : 'add') }}
            </button>
            <button v-if="word.id" type="button" @click="choose(selected.id)">
              {{ l('cancel') }}
            </button>
          </div>
        </form>
        <div class="line row" v-for="card in cards" :key="card.id">
          <b class="grow">{{ card.front }}</b>
          <span class="grow">{{ card.back }}</span>
          <button @click="word = { ...card }">{{ l('edit') }}</button>
          <button
            @click="
              confirmRemove(async () => {
                await words.remove(card.id)
                choose(selected.id)
              })
            "
          >
            {{ l('remove') }}
          </button>
        </div>
      </div>
      <p class="muted" v-else>{{ l('empty') }}</p>
    </div>
  </ToolPage>
</template>
