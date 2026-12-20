<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Link2, Plus, Unlink } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import type { BoardModel, Card, Relation } from './boardModel'

const props = defineProps<{ model: BoardModel; card: Card }>()
const emit = defineEmits<{ open: [number: number] }>()
const { t } = useI18n()
const choosing = ref(false)
const search = ref('')
const relation = ref<Relation | 'depends'>('related')
const linked = computed(() => {
  const number = props.card.number

  return props.model.board.links
    .filter((link) => link.source === number || link.target === number)
    .map((link) => {
      const outgoing = link.source === number
      const other = props.model.byNumber.value.get(
        outgoing ? link.target : link.source,
      )!.card
      const label = link.kind === 'blocks' && !outgoing ? 'depends' : link.kind

      return { link, other, label }
    })
})
const matches = computed(() => {
  const excluded = new Set([
    props.card.number,
    ...linked.value.map((item) => item.other.number),
  ])
  const query = search.value.trim().toLowerCase()

  return Array.from(props.model.byNumber.value.values(), (item) => item.card).filter(
    (card) =>
      !excluded.has(card.number) &&
      ('#' + card.number + ' ' + card.title).toLowerCase().includes(query),
  )
})

function choose() {
  relation.value = 'related'
  search.value = ''
  choosing.value = true
}

function add(other: Card) {
  if (relation.value === 'depends') {
    props.model.connect(other, props.card, 'blocks')
  } else {
    props.model.connect(props.card, other, relation.value)
  }

  choosing.value = false
}
</script>

<template>
  <section class="task-section">
    <header class="task-section-heading">
      <h2>
        <Link2 />
        {{ t('todo.links') }}
      </h2>
      <Button variant="ghost" size="sm" @click="choose">
        <Plus />
        {{ t('todo.linkCard') }}
      </Button>
    </header>
    <p v-if="!linked.length" class="task-empty">{{ t('todo.noLinks') }}</p>
    <div v-for="{ link, other, label } in linked" :key="other.number" class="task-link">
      <small>{{ t('todo.' + label) }}</small>
      <button type="button" class="task-link-title" @click="emit('open', other.number)">
        <span>#{{ other.number }}</span>
        {{ other.title }}
      </button>
      <Button
        variant="ghost"
        size="icon-xs"
        :aria-label="t('todo.unlink') + ' #' + other.number"
        @click="model.disconnect(link)"
      >
        <Unlink />
      </Button>
    </div>
    <Dialog v-model:open="choosing">
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{{ t('todo.linkCard') }}</DialogTitle>
          <DialogDescription>{{ t('todo.findCard') }}</DialogDescription>
        </DialogHeader>
        <AppSelect
          v-model="relation"
          class="task-select"
          :aria-label="t('todo.relation')"
          :options="
            ['related', 'blocks', 'depends'].map((value) => ({
              value,
              label: t('todo.' + value),
            }))
          "
        />
        <Input
          v-model="search"
          :placeholder="t('todo.findCard')"
          :aria-label="t('todo.findCard')"
        />
        <div class="task-choices">
          <Button
            v-for="other in matches"
            :key="other.number"
            variant="ghost"
            @click="add(other)"
          >
            #{{ other.number }} · {{ other.title }}
          </Button>
          <p v-if="!matches.length" class="task-empty">{{ t('todo.noMatches') }}</p>
        </div>
      </DialogContent>
    </Dialog>
  </section>
</template>
