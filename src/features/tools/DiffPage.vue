<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { ArrowLeftRight } from '@lucide/vue'
import type { LanguageSupport } from '@codemirror/language'
import {
  codeLanguage,
  codeLanguages,
  languageLabel,
} from '@/features/editors/markdownCode'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { useKit } from './kit'
import { takeText } from './toolText'
import DiffView from './DiffView.vue'
import TextSource from './TextSource.vue'
import ToolPage from './ToolPage.vue'

const { l } = useKit()
const transfer = takeText('diff')
const inputs = ref([transfer?.text ?? '', transfer?.other ?? ''])
const options = ref({ spaces: false, fold: false, json: false })
const lang = ref('text')
const language = shallowRef<LanguageSupport>()
const languages = computed(() =>
  codeLanguages.map(({ name }) => ({
    value: name,
    label: name === 'text' ? l('text') : languageLabel(name),
  })),
)

watch(lang, async (name) => {
  language.value = undefined

  if (name !== 'text') {
    const support = await codeLanguage(name)?.load()

    if (name === lang.value) {
      language.value = support
    }
  }
})

function load(index: number, text: string, name: string) {
  inputs.value[index] = text
  const mode = codeLanguage(name.split('.').pop() ?? '')

  if (mode) {
    lang.value = mode.name
  }
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button @click="inputs.reverse()">
        <ArrowLeftRight :size="16" />
        {{ l('swap') }}
      </button>
    </template>
    <div class="columns">
      <div v-for="(key, i) in ['source', 'newVersion']" :key="key" class="panel">
        <h2>{{ l(key) }}</h2>
        <TextSource documents @load="(text, name) => load(i, text, name)" />
        <textarea
          v-model="inputs[i]"
          rows="7"
          spellcheck="false"
          class="code"
          :aria-label="l(key)"
        />
      </div>
    </div>
    <div class="line">
      <AppSelect v-model="lang" :options="languages" :aria-label="l('language')" />
      <label v-for="key in ['spaces', 'fold', 'json'] as const" :key="key">
        <input type="checkbox" v-model="options[key]" />
        {{ l('diff_' + key) }}
      </label>
    </div>
    <DiffView
      :left="inputs[0]"
      :right="inputs[1]"
      :language="language"
      v-model="options"
    />
  </ToolPage>
</template>
