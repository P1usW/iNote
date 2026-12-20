<script setup lang="ts">
import { toggleDetails } from '@/ui/motion'
import { computed, ref, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRightLeft, BookOpen, ChevronDown, Code2, TriangleAlert } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import type { Settings } from '@/api'
import { useSequencePreview } from './useSequencePreview'

const props = defineProps<{ initial: string; theme: Settings['theme'] }>()
const emit = defineEmits<{ change: [text: string] }>()
const { t, tm, rt } = useI18n()
const source = ref(props.initial)
const tab = ref('code')
const actualSize = ref(false)
const zoomLabel = computed(() =>
  t(actualSize.value ? 'sequence.fit' : 'sequence.actualSize'),
)
const { url, hint, error } = useSequencePreview(source, toRef(props, 'theme'))

function update(event: Event) {
  source.value = (event.target as HTMLTextAreaElement).value
  emit('change', source.value)
}

defineExpose({ read: () => source.value })
</script>

<template>
  <div class="sequence-editor" :data-tab="tab">
    <div class="editor-tools">
      <Button
        v-for="name in ['code', 'preview']"
        :key="name"
        size="sm"
        :variant="tab === name ? 'secondary' : 'ghost'"
        :aria-pressed="tab === name"
        @click="tab = name"
      >
        <component :is="name === 'code' ? Code2 : ArrowRightLeft" />
        {{ t('sequence.' + name) }}
        <TriangleAlert v-if="name === 'preview' && error" class="text-destructive" />
      </Button>
    </div>
    <div class="panes">
      <section class="source">
        <h2>
          <Code2 />
          {{ t('sequence.code') }}
        </h2>
        <textarea
          :value="source"
          :aria-label="t('sequence.code')"
          spellcheck="false"
          wrap="off"
          @input="update"
        />
        <details @click="toggleDetails">
          <summary>
            <BookOpen />
            {{ t('sequence.syntax') }}
            <ChevronDown class="chevron" />
          </summary>
          <dl>
            <template v-for="(example, key) in tm('sequence.examples')" :key="key">
              <dt>{{ rt(example.title) }}</dt>
              <dd>
                <pre><code>{{ rt(example.code) }}</code></pre>
              </dd>
            </template>
          </dl>
        </details>
      </section>
      <section class="preview">
        <h2>
          <ArrowRightLeft />
          {{ t('sequence.preview') }}
        </h2>
        <div v-if="error" class="warning" role="status">
          <strong>
            <TriangleAlert />
            {{ t(error.message, { line: error.line }) }}
          </strong>
          <p v-if="url">{{ t('sequence.previous') }}</p>
          <pre v-if="error.details">{{ error.details }}</pre>
        </div>
        <div v-if="url" class="diagram">
          <button
            type="button"
            :class="{ 'actual-size': actualSize }"
            :title="zoomLabel"
            :aria-label="zoomLabel"
            @click="actualSize = !actualSize"
          >
            <img :src="url" :alt="t('sequenceDiagram')" />
          </button>
        </div>
        <div v-else-if="hint" class="hint" role="status">
          <ArrowRightLeft />
          <p>{{ t(hint) }}</p>
          <code v-if="hint === 'sequence.empty'">
            {{ t('sequence.examples.message.code') }}
          </code>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.sequence-editor,
section {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}
.sequence-editor {
  container-type: inline-size;
}
.editor-tools {
  display: none;
}
.panes {
  display: grid;
  grid-template-columns: minmax(0, 4fr) minmax(0, 6fr);
  grid-template-rows: minmax(0, 1fr);
  flex: 1;
  min-height: 0;
}
.source {
  border-right: 1px solid var(--border);
}
h2,
summary,
strong {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  font-weight: 550;
}
h2,
summary {
  padding: 12px 20px;
}
h2 {
  flex-shrink: 0;
  color: var(--muted-foreground);
  border-bottom: 1px solid var(--border);
}
svg {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}
textarea {
  flex: 1;
  min-height: 0;
  padding: 18px 20px;
  resize: none;
  font:
    14px/1.7 Consolas,
    monospace;
  tab-size: 4;
  outline: none;
}
details {
  border-top: 1px solid var(--border);
}
summary {
  cursor: pointer;
  list-style: none;
}
summary:hover {
  background: var(--muted);
}
.chevron {
  margin-left: auto;
  transform: rotate(-90deg);
}
details[open] .chevron {
  transform: none;
}
dl {
  padding: 0 20px 16px;
  overflow: auto;
  max-height: 32vh;
  font-size: 13px;
}
dt {
  margin: 12px 0 5px;
}
dt:first-child {
  margin-top: 0;
}
dd,
.hint code {
  background: var(--muted);
  padding: 8px 10px;
  border-radius: var(--radius);
  font-size: 12px;
}
pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.diagram {
  flex: 1;
  overflow: auto;
  padding: 16px;
}
.diagram button {
  display: block;
  width: max-content;
  max-width: 100%;
  margin-inline: auto;
  cursor: zoom-in;
}
.diagram .actual-size {
  max-width: none;
  cursor: zoom-out;
}
.hint {
  display: grid;
  justify-items: center;
  gap: 14px;
  margin: auto;
  max-width: 360px;
  padding: 20px;
  text-align: center;
  color: var(--muted-foreground);
}
.hint svg {
  width: 30px;
  height: 30px;
}
.hint code {
  color: var(--foreground);
}
.warning {
  flex-shrink: 0;
  padding: 12px 20px;
  overflow: auto;
  max-height: 40%;
  font-size: 12px;
  background: var(--muted);
}
.warning strong {
  color: var(--destructive);
}
.warning pre,
.warning p {
  margin-top: 6px;
}
@container (width < 760px) {
  .editor-tools {
    display: flex;
  }
  .panes {
    grid-template-columns: minmax(0, 1fr);
  }
  .source,
  .preview {
    animation: ui-fade-in var(--motion-fast) ease-out;
  }
  .source {
    border-right: none;
  }
  h2,
  [data-tab='code'] .preview,
  [data-tab='preview'] .source {
    display: none;
  }
}
</style>
