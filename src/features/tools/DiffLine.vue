<script setup lang="ts">
import { computed } from 'vue'
import { classHighlighter, highlightTree } from '@lezer/highlight'
import type { LanguageSupport } from '@codemirror/language'
import type { Side } from './diffModel'

const props = defineProps<{ side: Side; language?: LanguageSupport; sign: string }>()
const tokens = computed(() => {
  const { text, pieces } = props.side
  const spans: { from: number; to: number; classes: string }[] = []

  if (props.language && text.length < 12000) {
    highlightTree(
      props.language.language.parser.parse(text),
      classHighlighter,
      (from, to, classes) => {
        spans.push({ from, to, classes })
      },
    )
  }

  const result: { value: string; changed: boolean; classes: string }[] = []
  let pos = 0
  let index = 0

  for (const piece of pieces) {
    const end = pos + piece.value.length

    while (pos < end) {
      const token = spans[index]
      const inside = token && token.from <= pos
      const next = Math.min(end, inside ? token.to : (token?.from ?? end))

      result.push({
        value: text.slice(pos, next),
        classes: inside ? token.classes : '',
        changed: piece.changed,
      })
      pos = next

      if (token && pos >= token.to) {
        index++
      }
    }
  }

  return result
})
</script>

<template>
  <div class="diff-line">
    <span class="gutter">{{ side.number }} {{ sign }}</span>
    <code>
      <span
        v-for="(token, i) in tokens"
        :key="i"
        :class="[token.classes, { edited: token.changed }]"
      >
        {{ token.value }}
      </span>
    </code>
  </div>
</template>

<style scoped>
.diff-line {
  display: flex;
  gap: 10px;
  min-width: 0;
  padding: 2px 8px;
  line-height: 1.55;
}
code {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  min-width: 0;
}
.gutter {
  width: 6ch;
  flex: none;
  text-align: right;
  color: var(--muted-foreground);
  user-select: none;
  white-space: pre;
}
.edited {
  background: var(--edit);
  border-radius: 2px;
}
.tok-keyword,
.tok-bool,
.tok-atom,
.tok-tagName {
  color: light-dark(#96338a, #f3a5ee);
}
.tok-number,
.tok-propertyName,
.tok-variableName {
  color: light-dark(#1755a5, #9ecaff);
}
.tok-string {
  color: light-dark(#237032, #9eedae);
}
.tok-comment {
  color: var(--muted-foreground);
  font-style: italic;
}
</style>
