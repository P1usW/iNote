<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { computed, nextTick, ref } from 'vue'
import { useEventListener } from '@vueuse/core'
import { words as w } from '@/i18n'
import { id, useStudio } from './studio'
import { exportArt, saveFile, svgSource } from './media'

type Branch = {
  id: string
  parent: string
  text: string
  color: string
  icon: string
  notes: string
  size: number
  bold: boolean
  collapsed: boolean
}
const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const { model, read, travel } = useStudio<{
  nodes: Branch[]
  direction: 'both' | 'left' | 'right'
}>(props.initial, emit)

defineExpose({ read })
const selected = ref('root')
const svg = ref<SVGSVGElement>()
const holder = ref<HTMLElement>()
const input = ref<HTMLInputElement>()
const zoom = ref(1)
const root = computed(() => model.value.nodes.find((n) => n.id === 'root')!)
const current = computed(
  () => model.value.nodes.find((n) => n.id === selected.value) ?? root.value,
)

function children(key: string) {
  return model.value.nodes.filter((n) => n.parent === key)
}

function descendants(key: string): string[] {
  return [key, ...children(key).flatMap((n) => descendants(n.id))]
}

const choices = computed(() => {
  const exclude = new Set(descendants(current.value.id))

  return model.value.nodes.filter((n) => !exclude.has(n.id))
})

type Box = { x: number; y: number; node: Branch }
const layout = computed(() => {
  const boxes: Box[] = []
  const edges: { d: string; color: string }[] = []
  const base = { x: 0, y: 0, node: root.value }
  const span = (b: Branch): number =>
    b.collapsed
      ? 1
      : Math.max(
          1,
          children(b.id).reduce((a, c) => a + span(c), 0),
        )

  function place(nodes: Branch[], parent: Box, sign: number) {
    let top = parent.y - nodes.reduce((a, b) => a + span(b), 0) * 43

    for (const n of nodes) {
      const h = span(n) * 86
      const item = { x: parent.x + 294 * sign, y: top + h / 2, node: n }

      boxes.push(item)
      const mid = (parent.x + item.x) / 2

      edges.push({
        d:
          'M' +
          parent.x +
          ' ' +
          parent.y +
          ' C' +
          mid +
          ' ' +
          parent.y +
          ' ' +
          mid +
          ' ' +
          item.y +
          ' ' +
          item.x +
          ' ' +
          item.y,
        color: n.color,
      })

      if (!n.collapsed) {
        place(children(n.id), item, sign)
      }

      top += h
    }
  }

  boxes.push(base)
  const first = root.value.collapsed ? [] : children('root')

  for (const sign of [-1, 1]) {
    place(
      first.filter((_, i) =>
        model.value.direction === 'both'
          ? (i % 2 === 0 ? 1 : -1) === sign
          : (model.value.direction === 'left' ? -1 : 1) === sign,
      ),
      base,
      sign,
    )
  }

  const xs = boxes.map((b) => b.x)
  const ys = boxes.map((b) => b.y)
  const x = Math.min(...xs) - 170
  const y = Math.min(...ys) - 100
  const width = Math.max(...xs) + 170 - x
  const height = Math.max(...ys) + 100 - y

  return { boxes, edges, width, height, view: [x, y, width, height] }
})

function focus() {
  return nextTick(() => {
    if (holder.value && layout.value.width * zoom.value > holder.value.clientWidth) {
      fit()
    }

    input.value?.focus()
    input.value?.select()
  })
}

function add(sibling = false) {
  const parent = sibling && current.value.parent ? current.value.parent : current.value.id
  const p = model.value.nodes.find((n) => n.id === parent)!

  p.collapsed = false
  const node = {
    id: id(),
    parent,
    text: w.value.branch,
    color:
      parent === 'root'
        ? ['#4469a4', '#ac5943', '#8360a7', '#348674'][children(parent).length % 4]
        : p.color,
    icon: '',
    notes: '',
    size: 15,
    bold: false,
    collapsed: false,
  }

  model.value.nodes.push(node)
  selected.value = node.id

  return focus()
}

function remove() {
  if (!current.value.parent) {
    return
  }

  const ids = new Set(descendants(current.value.id))

  selected.value = current.value.parent
  model.value.nodes = model.value.nodes.filter((n) => !ids.has(n.id))
}

function keys(e: KeyboardEvent) {
  if (e.target !== input.value && e.target !== holder.value) {
    return
  }

  if (e.key === 'Tab' || e.key === 'Enter') {
    e.preventDefault()

    return add(e.key === 'Enter')
  }

  if (e.key === 'Delete' && e.target === holder.value) {
    remove()
  }
}

function save(format: string) {
  if (format === 'md') {
    function markdown(n: Branch, depth: number): string {
      return (
        '  '.repeat(depth) +
        '- ' +
        n.icon +
        ' ' +
        n.text +
        (n.notes ? ' — ' + n.notes : '') +
        '\n' +
        children(n.id)
          .map((a) => markdown(a, depth + 1))
          .join('')
      )
    }

    return saveFile('mind.md', markdown(root.value, 0))
  }

  return exportArt('mind', format, [svgSource(svg.value!, layout.value.view)])
}

let pan: number[] | undefined

function start(e: PointerEvent) {
  const d = holder.value!

  pan = [e.clientX + d.scrollLeft, e.clientY + d.scrollTop]
}

useEventListener(window, 'pointermove', (e) => {
  if (pan && e.buttons) {
    holder.value?.scrollTo(pan[0] - e.clientX, pan[1] - e.clientY)
  }
})
useEventListener(window, 'pointerup', () => {
  pan = undefined
})

function fit() {
  zoom.value = Math.min(
    holder.value!.clientWidth / layout.value.width,
    holder.value!.clientHeight / layout.value.height,
    1.5,
  )
}
</script>

<template>
  <div class="studio" @keydown="keys">
    <div class="bar">
      <button class="active" @click="add()">+ {{ w.branch }} · Tab</button>
      <button @click="add(true)">{{ w.sibling }} · Enter</button>
      <AppSelect
        v-model="model.direction"
        :options="
          (['both', 'left', 'right'] as const).map((value) => ({
            value,
            label: w[value],
          }))
        "
      />
      <button @click="travel()">↶</button>
      <button @click="travel(true)">↷</button>
      <button @click="zoom = Math.max(0.1, zoom - 0.1)">−</button>
      {{ Math.round(zoom * 100) }}%
      <button @click="zoom = Math.min(3, zoom + 0.1)">+</button>
      <button @click="fit">{{ w.fit }}</button>
      <span class="spacer" />
      <button v-for="f in ['png', 'svg', 'md']" :key="f" @click="save(f)">
        {{ f.toUpperCase() }}
      </button>
    </div>
    <div class="area">
      <div ref="holder" tabindex="0" class="viewport map" @pointerdown="start">
        <svg
          ref="svg"
          class="art"
          :viewBox="layout.view.join(' ')"
          :width="layout.width * zoom"
          :height="layout.height * zoom"
          font-family="Inter,sans-serif"
        >
          <path
            v-for="l in layout.edges"
            :key="l.d"
            :d="l.d"
            :stroke="l.color"
            stroke-width="3"
            fill="none"
          />
          <g
            v-for="{ x, y, node: n } in layout.boxes"
            :key="n.id"
            :transform="'translate(' + x + ' ' + y + ')'"
            cursor="pointer"
            @pointerdown.stop="
              () => {
                selected = n.id
                holder?.focus()
              }
            "
            @dblclick="focus"
          >
            <rect
              v-if="current === n"
              data-ui
              x="-120"
              y="-35"
              width="240"
              height="70"
              rx="18"
              stroke="#799ee5"
              stroke-width="2"
              fill="none"
            />
            <rect x="-114" y="-29" width="228" height="58" rx="13" :fill="n.color" />
            <text
              text-anchor="middle"
              fill="white"
              :font-size="n.size"
              :font-weight="n.bold ? 700 : 400"
              y="5"
              :textLength="n.text.length * n.size * 0.6 > 186 ? 186 : undefined"
              lengthAdjust="spacingAndGlyphs"
            >
              {{ n.icon }} {{ n.text }} {{ n.notes ? ' •' : '' }}
            </text>
            <title>{{ n.notes || n.text }}</title>
            <g v-if="children(n.id).length" @click.stop="n.collapsed = !n.collapsed">
              <circle cx="112" r="11" fill="#ffffff" :stroke="n.color" />
              <text x="112" y="5" text-anchor="middle">
                {{ n.collapsed ? '+' : '−' }}
              </text>
            </g>
          </g>
        </svg>
      </div>
      <aside class="rail">
        <label>
          {{ w.name }}
          <input ref="input" v-model="current.text" />
        </label>
        <label v-if="current.parent">
          {{ w.parent }}
          <AppSelect
            v-model="current.parent"
            :options="choices.map((p) => ({ value: p.id, label: p.text }))"
          />
        </label>
        <label>
          {{ w.icon }}
          <input v-model="current.icon" maxlength="6" placeholder="★" />
        </label>
        <label>
          {{ w.color }}
          <input v-model="current.color" type="color" />
        </label>
        <label>
          {{ w.size }}
          <input v-model.number="current.size" type="range" min="10" max="28" />
        </label>
        <label>
          <input v-model="current.bold" type="checkbox" />
          {{ w.bold }}
        </label>
        <label>
          {{ w.comment }}
          <textarea v-model="current.notes" />
        </label>
        <button
          v-if="children(current.id).length"
          @click="current.collapsed = !current.collapsed"
        >
          {{ current.collapsed ? w.expand : w.fold }}
        </button>
        <button v-if="current.parent" @click="remove">{{ w.remove }}</button>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.map {
  display: grid;
  place-items: safe center;
  cursor: grab;
  background-image: radial-gradient(var(--border) 1px, transparent 1px);
  background-size: 18px 18px;
}
</style>
