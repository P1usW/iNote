<script setup lang="ts">
import { computed, ref } from 'vue'
import { useKit } from './kit'
import type { Branch } from './jsonModel'

const props = defineProps<{ source: string; root: Branch }>()
const { l, copy } = useKit()
const query = ref('')
const closed = ref(new Set<string>())
const limit = ref(200)
const list = computed(() => {
  const items: { node: Branch; level: number }[] = []
  const q = query.value.toLowerCase()

  function visit(node: Branch, level: number) {
    if (items.length > limit.value) {
      return
    }

    if (
      !q ||
      node.path.toLowerCase().includes(q) ||
      node.label.toLowerCase().includes(q)
    ) {
      items.push({ node, level })
    }

    if (q || !closed.value.has(node.path)) {
      for (const child of node.children) {
        visit(child, level + 1)
      }
    }
  }

  visit(props.root, 0)

  return items
})
</script>

<template>
  <input v-model="query" type="search" :placeholder="l('search')" />
  <div class="output code">
    <div
      v-for="{ node, level } in list.slice(0, limit)"
      :key="node.start"
      class="line row"
      :style="{ marginLeft: Math.min(level, 10) * 13 + 'px' }"
    >
      <button
        class="bare"
        v-if="node.children.length"
        @click="closed.has(node.path) ? closed.delete(node.path) : closed.add(node.path)"
      >
        {{ closed.has(node.path) ? '▸' : '▾' }}
      </button>
      <span class="grow">
        <b>{{ node.key }}</b>
        · {{ node.label }}
      </span>
      <button :title="node.path" @click="copy(node.path)">{{ l('path') }}</button>
      <button @click="copy(source.slice(node.start, node.end))">{{ l('copy') }}</button>
    </div>
    <button v-if="list.length > limit" @click="limit += 200">+ 200</button>
  </div>
</template>
