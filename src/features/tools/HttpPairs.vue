<script setup lang="ts">
import { pair, sensitive, type Pair } from './httpModel'
import { useKit } from './kit'

const rows = defineModel<Pair[]>({ required: true })

defineProps<{ files?: boolean }>()
const { l } = useKit()

function file(p: Pair, event: Event) {
  p.file = (event.target as HTMLInputElement).files?.[0]
}
</script>

<template>
  <div class="stack">
    <div v-for="(row, i) in rows" :key="i" class="line row">
      <input type="checkbox" v-model="row.enabled" :aria-label="l('enabled')" />
      <input class="grow" v-model="row.name" :placeholder="l('key')" />
      <input
        v-if="!row.file"
        class="grow"
        :type="row.secret || sensitive(row.name) ? 'password' : 'text'"
        v-model="row.value"
        :placeholder="l('value')"
      />
      <input
        v-if="files"
        type="file"
        class="w-48"
        :aria-label="l('file')"
        @change="file(row, $event)"
      />
      <label>
        <input
          type="checkbox"
          :checked="row.secret || sensitive(row.name)"
          :disabled="sensitive(row.name)"
          @change="row.secret = !row.secret"
        />
        {{ l('private') }}
      </label>
      <button :aria-label="l('remove')" @click="rows.splice(i, 1)">×</button>
    </div>
    <button @click="rows.push(pair())">+ {{ l('add') }}</button>
  </div>
</template>
