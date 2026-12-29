<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, ArrowUp, Check, Copy, Search } from '@lucide/vue'
import { DOMSerializer } from '@milkdown/kit/prose/model'
import { Button } from '@/components/ui/button'
import mark from '@/assets/mark.svg'
import { markdownSections } from '@/i18n'
import { homeRoute } from '@/navigation'
import { report } from '@/ui/feedback'
import { createPreviewParser } from './markdownPreview'

const { t } = useI18n()
const router = useRouter()
const search = ref('')
const scroller = ref<HTMLElement>()
const current = ref('')
const copied = ref('')
const preview = shallowRef<(code: string) => Node>()
let parser: Awaited<ReturnType<typeof createPreviewParser>> | undefined
let disposed = false
let timer: ReturnType<typeof setTimeout> | undefined

function back() {
  const previous = router.options.history.state.back

  if (typeof previous === 'string' && previous) {
    router.back()
  } else {
    return router.replace(homeRoute())
  }
}

function normalize(text: string) {
  return text.toLowerCase().replaceAll('ё', 'е')
}

const sections = computed(() => {
  const query = normalize(search.value.trim())

  return markdownSections.value
    .map(({ title, examples }) => ({
      title,
      examples: examples.filter((item) =>
        normalize([title, item.title, item.hint, item.code].join(' ')).includes(query),
      ),
    }))
    .filter((section) => section.examples.length)
})

function updateCurrent() {
  const area = scroller.value

  if (!area) {
    return
  }

  const top = area.getBoundingClientRect().top + 40
  const topics = area.querySelectorAll<HTMLElement>('[data-topic]')
  let index = 0

  if (area.scrollTop > 0 && area.scrollHeight - area.clientHeight - area.scrollTop < 2) {
    index = topics.length - 1
  } else {
    while (topics[index + 1]?.getBoundingClientRect().top <= top) {
      index++
    }
  }

  current.value = sections.value[index]?.title ?? ''
}

function jump(index: number) {
  const heading = scroller.value?.querySelectorAll<HTMLElement>('[data-topic]')[index]

  heading?.scrollIntoView({ block: 'start' })
  heading?.focus({ preventScroll: true })
}

watch(
  sections,
  () => {
    scroller.value?.scrollTo(0, 0)
    updateCurrent()
  },
  { flush: 'post' },
)

async function copy(code: string) {
  try {
    await navigator.clipboard.writeText(code)
    clearTimeout(timer)
    copied.value = code
    timer = setTimeout(() => {
      copied.value = ''
    }, 1600)
  } catch (error) {
    report(error)
  }
}

function vPreview(
  el: HTMLElement,
  { value, oldValue }: { value: string; oldValue?: string },
) {
  if (preview.value && value !== oldValue) {
    el.replaceChildren(preview.value(value))
  }
}

onMounted(async () => {
  updateCurrent()

  try {
    parser = await createPreviewParser()

    if (disposed) {
      await parser.destroy()

      return
    }

    const { parse, schema } = parser
    const base = DOMSerializer.fromSchema(schema)

    // Examples must not fetch remote images or navigate the application webview.
    const serializer = new DOMSerializer(
      { ...base.nodes, image: (node) => ['img', { src: mark, alt: node.attrs.alt }] },
      { ...base.marks, link: () => ['span', { class: 'example-link' }, 0] },
    )

    preview.value = (code) => serializer.serializeFragment(parse(code).content)
  } catch (error) {
    report(error)
  }
})

onBeforeUnmount(() => {
  disposed = true
  clearTimeout(timer)

  return parser?.destroy()
})
</script>

<template>
  <section class="guide" data-quiet aria-labelledby="markdown-title">
    <header>
      <Button size="sm" variant="ghost" @click="back">
        <ArrowLeft />
        {{ t('back') }}
      </Button>
      <label class="find-rule">
        <Search class="size-4 shrink-0" />
        <input
          v-model="search"
          type="search"
          :aria-label="t('markdownHelp.search')"
          :placeholder="t('markdownHelp.search')"
        />
      </label>
      <Button
        size="icon-sm"
        variant="ghost"
        :aria-label="t('markdownHelp.top')"
        :title="t('markdownHelp.top')"
        @click="scroller?.scrollTo(0, 0)"
      >
        <ArrowUp />
      </Button>
    </header>
    <div ref="scroller" class="guide-scroll" @scroll.passive="updateCurrent">
      <div class="guide-body">
        <div class="intro">
          <h1 id="markdown-title">{{ t('markdownHelp.title') }}</h1>
          <p>{{ t('markdownHelp.intro') }}</p>
        </div>
        <nav v-if="sections.length" :aria-label="t('markdownHelp.contents')">
          <h2>{{ t('markdownHelp.contents') }}</h2>
          <button
            v-for="(section, index) in sections"
            :key="section.title"
            :aria-current="current === section.title ? 'location' : undefined"
            @click="jump(index)"
          >
            {{ section.title }}
          </button>
        </nav>
        <div class="topics">
          <p v-if="!sections.length" role="status">{{ t('markdownHelp.empty') }}</p>
          <section v-for="section in sections" :key="section.title">
            <h2 data-topic tabindex="-1">{{ section.title }}</h2>
            <article v-for="item in section.examples" :key="item.title">
              <h3>{{ item.title }}</h3>
              <p>{{ item.hint }}</p>
              <div class="example">
                <div class="sample">
                  <div class="caption">
                    {{ t('markdownHelp.input') }}
                    <Button
                      variant="ghost"
                      size="icon-xs"
                      :title="copied === item.code ? t('markdownHelp.copied') : t('copy')"
                      :aria-label="t('markdownHelp.copy', { title: item.title })"
                      @click="copy(item.code)"
                    >
                      <Check v-if="copied === item.code" />
                      <Copy v-else />
                    </Button>
                  </div>
                  <pre><code>{{ item.code }}</code></pre>
                </div>
                <div class="output">
                  <div class="caption">{{ t('markdownHelp.result') }}</div>
                  <div v-if="preview" v-preview="item.code" class="rendered"></div>
                </div>
              </div>
            </article>
          </section>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.guide {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  container-type: inline-size;
}
header {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px clamp(12px, 3cqw, 36px);
  border-bottom: 1px solid var(--border);
}
.find-rule {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
  width: 310px;
  min-width: 0;
  padding: 7px 10px;
  border: 1px solid var(--input);
  border-radius: var(--radius);
  color: var(--muted-foreground);
  &:focus-within {
    border-color: var(--ring);
  }
  input {
    width: 100%;
    min-width: 0;
    font-size: 13px;
    color: var(--foreground);
    outline: none;
  }
}
.guide-scroll {
  overflow-y: auto;
  scroll-padding-top: 24px;
}
.guide-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 196px;
  gap: 28px clamp(28px, 5cqw, 64px);
  max-width: 1180px;
  margin: 0 auto;
  padding: clamp(18px, 4cqw, 52px) clamp(16px, 4cqw, 48px) 72px;
}
.intro {
  grid-column: 1;
}
.intro p,
article > p,
.topics > p {
  color: var(--muted-foreground);
  line-height: 1.6;
  margin-top: 6px;
  text-wrap: pretty;
}
.intro p {
  margin-top: 12px;
}
nav {
  grid-column: 2;
  grid-row: 1 / span 2;
  position: sticky;
  top: 24px;
  align-self: start;
  display: flex;
  flex-direction: column;
  max-height: calc(100vh - 180px);
  overflow: auto;
  h2 {
    margin: 0 10px 8px;
    font-size: 14px;
  }
  button {
    border-radius: calc(var(--radius) - 3px);
    padding: 7px 10px;
    font-size: 13px;
    line-height: 1.4;
    text-align: left;
    color: var(--muted-foreground);
    &:hover,
    &[aria-current] {
      background: var(--muted);
      color: var(--foreground);
    }
    &[aria-current] {
      font-weight: 550;
    }
  }
}
.topics {
  min-width: 0;
  section + section {
    margin-top: 40px;
  }
  h2 {
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border);
    font-size: 22px;
    letter-spacing: -0.035em;
    outline: none;
  }
}
article {
  margin-top: 22px;
  h3 {
    font-size: 16px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
}
.example {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
  margin-top: 12px;
}
.sample,
.output {
  min-width: 0;
  padding: 10px 16px 16px;
}
.sample {
  background: var(--muted);
  border-right: 1px solid var(--border);
  pre {
    font-size: 13px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.65;
  }
}
.caption {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 24px;
  margin-bottom: 7px;
  color: var(--muted-foreground);
  font-size: 12px;
  font-weight: 500;
  button:hover {
    background: var(--background);
  }
}
.rendered {
  overflow-wrap: anywhere;
  line-height: 1.55;
}
.rendered :deep() {
  :is(h1, h2, h3, h4, h5, h6) {
    font-weight: 600;
    line-height: 1.4;
    letter-spacing: -0.02em;
  }
  h1 {
    font-size: 1.65em;
  }
  h2 {
    font-size: 1.4em;
  }
  h3 {
    font-size: 1.2em;
  }
  h4 {
    font-size: 1.05em;
  }
  h6 {
    font-size: 0.9em;
  }
  p + p,
  p + hr,
  hr + p,
  pre + pre,
  dl,
  p + blockquote {
    margin-top: 0.65em;
  }
  ul,
  ol {
    padding-left: 1.45em;
    list-style: disc;
  }
  ol {
    list-style: decimal;
  }
  li[data-item-type='task'] {
    list-style: none;
    position: relative;
    &::before {
      position: absolute;
      left: -1.35em;
      content: '☐';
    }
    &[data-checked='true']::before {
      content: '☑';
    }
  }
  blockquote {
    border-left: 3px solid var(--ring);
    padding-left: 12px;
  }
  code,
  pre {
    font-size: 13px;
    background: var(--muted);
    border-radius: 4px;
    padding: 2px 4px;
  }
  pre {
    padding: 10px;
    white-space: pre-wrap;
    code {
      padding: 0;
    }
  }
  img {
    width: 48px;
  }
  .example-link {
    color: light-dark(#0969da, #4daafc);
    text-decoration: underline;
  }
  dl {
    display: flex;
    gap: 8px;
    font-size: 0.9em;
  }
  table {
    width: 100%;
    font-size: 13px;
  }
  th,
  td {
    border: 1px solid var(--border);
    padding: 4px 6px;
    text-align: left;
  }
  th {
    background: var(--muted);
  }
}
@container (width < 870px) {
  .guide-body {
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
  }
  nav {
    position: static;
    grid-column: 1;
    grid-row: 2;
    flex-flow: row wrap;
    max-height: none;
    overflow: visible;
    gap: 5px;
    h2 {
      display: none;
    }
    button {
      border: 1px solid var(--border);
      padding: 5px 9px;
    }
  }
}
@container (width < 580px) {
  .example {
    grid-template-columns: minmax(0, 1fr);
  }
  .sample {
    border-right: 0;
    border-bottom: 1px solid var(--border);
  }
}
</style>
