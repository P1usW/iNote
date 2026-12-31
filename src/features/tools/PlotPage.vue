<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref } from 'vue'
import PlotCanvas from './PlotCanvas.vue'
import ToolPage from './ToolPage.vue'
import { parseFormula } from './plotModel'
import { useKit } from './kit'

const { l, download } = useKit()
const colors = ['#4285ee', '#ec7156', '#24aa78', '#ae71ee', '#e7ab20']
const curves = ref(
  ['sin(x)', 'cos(x)'].map((expr, i) => ({ expr, color: colors[i], visible: true })),
)
const plot = ref<InstanceType<typeof PlotCanvas>>()
const degrees = ref(false)
const lines = computed(() =>
  curves.value.map((c) => {
    try {
      return parseFormula(c.expr, degrees.value)
    } catch {
      return null
    }
  }),
)

function save() {
  plot.value?.canvas?.toBlob((blob) => {
    if (blob) {
      return download('graph.png', blob)
    }
  })
}
</script>

<template>
  <ToolPage>
    <template #actions><button @click="save">PNG</button></template>
    <div class="columns aside-grid">
      <div class="stack">
        <div v-for="(c, i) in curves" :key="i" class="panel">
          <div class="line">
            <input type="checkbox" v-model="c.visible" :aria-label="l('show')" />
            <input type="color" v-model="c.color" :aria-label="l('color')" />
            <button
              class="ml-auto"
              @click="curves.splice(i, 1)"
              :aria-label="l('remove')"
            >
              ×
            </button>
          </div>
          <label>
            y =
            <input v-model="c.expr" class="code" spellcheck="false" />
          </label>
          <small v-if="!lines[i]" class="bad">{{ l('invalid') }}</small>
        </div>
        <button
          @click="
            curves.push({
              expr: 'x',
              color: colors[curves.length % colors.length],
              visible: true,
            })
          "
        >
          + {{ l('curve') }}
        </button>
        <AppSelect
          v-model="degrees"
          :aria-label="l('angle')"
          :options="[
            { value: false, label: l('radians') },
            { value: true, label: l('degrees') },
          ]"
        />
        <small>+ − * / ^ · sin cos tan sqrt abs ln log exp · pi e</small>
      </div>
      <PlotCanvas ref="plot" :lines="lines" :curves="curves" />
    </div>
  </ToolPage>
</template>
