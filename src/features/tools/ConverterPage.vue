<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { ref, computed } from 'vue'
import { ArrowRightLeft } from '@lucide/vue'
import { units, convert } from './universal'
import { useKit } from './kit'
import ToolPage from './ToolPage.vue'

const { l, copy } = useKit()
const category = ref('length')
const options = computed(() => Object.keys(units[category.value]))
const pair = ref(['m', 'km'])
const values = ref(['1', '0.001'])
const last = ref(0)

function update(i: number) {
  last.value = i
  values.value[1 - i] = convert(
    values.value[i],
    category.value,
    pair.value[i],
    pair.value[1 - i],
  )
}

function selectCategory(key: string) {
  category.value = key
  pair.value = options.value.slice(0, 2)
  update(last.value)
}

function swap() {
  pair.value.reverse()
  update(last.value)
}
</script>

<template>
  <ToolPage>
    <div class="line">
      <button
        v-for="(_, key) in units"
        :key="key"
        :aria-pressed="category === key"
        @click="selectCategory(String(key))"
      >
        {{ l(String(key)) }}
      </button>
    </div>
    <div class="panel">
      <div class="line">
        <template v-for="i in [0, 1]" :key="i">
          <button v-if="i" :aria-label="l('swap')" @click="swap">
            <ArrowRightLeft class="size-4" />
          </button>
          <div class="stack grow">
            <AppSelect
              v-model="pair[i]"
              :aria-label="l(category)"
              @change="update(last)"
              :options="options"
            />
            <input
              v-model="values[i]"
              inputmode="decimal"
              :aria-label="pair[i]"
              class="number"
              style="height: auto; font-size: clamp(18px, 3vw, 32px)"
              @input="update(i)"
            />
            <button :disabled="!values[i]" @click="copy(values[i])">
              {{ l('copy') }}
            </button>
          </div>
        </template>
      </div>
      <p v-if="values[last] && !values[1 - last]" class="bad">{{ l('invalid') }}</p>
    </div>
  </ToolPage>
</template>
