<script setup lang="ts">
import { toggleDetails } from '@/ui/motion'
import { computed, ref } from 'vue'
import { words as w } from '@/i18n'
import { useI18n } from 'vue-i18n'
import { type FlowNode, type FlowEdge, textSizes, textFonts } from './diagramModel'
import { exportArt, svgSource } from './studio/media'

const props = defineProps<{ nodes: FlowNode[]; edges: FlowEdge[] }>()
const transparent = ref(false)
const selection = ref(false)
const { t } = useI18n()
const art = ref<SVGSVGElement>()
const list = computed(() => {
  const groups = new Set(
    props.nodes.filter((n) => n.selected && n.data.kind === 'group').map((n) => n.id),
  )

  return props.nodes
    .filter((n) => !selection.value || n.selected || groups.has(n.data.groupId ?? ''))
    .map((n) => ({
      ...n.data,
      ...n.position,
      id: n.id,
      w: n.measured?.width ?? n.width ?? 178,
      h: n.measured?.height ?? n.height ?? 72,
    }))
    .sort((a, b) => Number(b.kind === 'group') - Number(a.kind === 'group'))
})
const view = computed(() => {
  const x = Math.min(...list.value.map((n) => n.x)) - 22
  const y = Math.min(...list.value.map((n) => n.y)) - 22

  return [
    x,
    y,
    Math.max(...list.value.map((n) => n.x + n.w)) - x + 22,
    Math.max(...list.value.map((n) => n.y + n.h)) - y + 22,
  ]
})
const wires = computed(() =>
  props.edges.flatMap((e) => {
    const a = list.value.find((n) => n.id === e.source)
    const b = list.value.find((n) => n.id === e.target)

    if (!a || !b) {
      return []
    }

    const x = a.x + a.w
    const y = a.y + a.h / 2
    const u = b.x
    const v = b.y + b.h / 2
    const dx = Math.max(50, Math.abs(u - x) / 2)

    return [
      {
        ...e,
        path:
          'M' +
          x +
          ' ' +
          y +
          ' C' +
          (x + dx) +
          ' ' +
          y +
          ' ' +
          (u - dx) +
          ' ' +
          v +
          ' ' +
          u +
          ' ' +
          v,
        x: (x + u) / 2,
        y: (y + v) / 2 - 5,
      },
    ]
  }),
)

function save(format: string) {
  return exportArt('diagram', format, [
    svgSource(art.value!, view.value, transparent.value),
  ])
}
</script>

<template>
  <details @click="toggleDetails" class="exporter">
    <summary>{{ w.export }}</summary>
    <div class="studio-bar">
      <label>
        <input v-model="transparent" type="checkbox" />
        {{ w.transparent }}
      </label>
      <label>
        <input v-model="selection" type="checkbox" />
        {{ w.selection }}
      </label>
      <button :disabled="!list.length" @click="save('png')">PNG</button>
      <button :disabled="!list.length" @click="save('svg')">SVG</button>
    </div>
  </details>
  <div v-if="list.length" hidden>
    <svg
      ref="art"
      :viewBox="view.join(' ')"
      font-family="Inter,sans-serif"
      fill="#26384a"
    >
      <defs>
        <marker
          id="tip"
          markerWidth="8"
          markerHeight="8"
          refX="8"
          refY="4"
          orient="auto-start-reverse"
        >
          <path d="M0 0 L8 4 L0 8Z" fill="#63798b" />
        </marker>
      </defs>
      <g v-for="n in list" :key="n.id" :transform="'translate(' + n.x + ' ' + n.y + ')'">
        <image v-if="n.kind === 'imageNode'" :href="n.src" :width="n.w" :height="n.h" />
        <g v-else-if="n.kind === 'text'">
          <text
            v-for="(line, i) in n.label.split('\n')"
            :key="i"
            :y="(i + 1) * ((n.textStyle ? textSizes[n.textStyle.size] : 14) + 3)"
            :fill="n.textStyle?.color"
            :font-size="n.textStyle ? textSizes[n.textStyle.size] : 14"
            :font-family="n.textStyle ? textFonts[n.textStyle.font] : undefined"
          >
            {{ line }}
          </text>
        </g>
        <template v-else>
          <path
            v-if="
              n.kind === 'triangle' || n.kind === 'decision' || n.kind === 'condition'
            "
            :d="
              'M' +
              n.w / 2 +
              ' 0 L' +
              n.w +
              ' ' +
              (n.kind === 'triangle' ? n.h : n.h / 2) +
              ' L' +
              n.w / 2 +
              ' ' +
              n.h +
              ' L0 ' +
              (n.kind === 'triangle' ? n.h : n.h / 2) +
              'Z'
            "
            stroke="#839baa"
            fill="#f3f8fa"
          />
          <rect
            v-else
            :width="n.w"
            :height="n.h"
            :rx="n.kind === 'circle' || n.kind === 'terminator' ? 45 : 11"
            :fill="n.kind === 'group' ? '#7198bb20' : '#f3f8fa'"
            stroke="#839baa"
          />
          <text
            v-if="n.kind !== 'group'"
            :x="n.w / 2"
            :y="n.h / 2 - 5"
            text-anchor="middle"
            font-size="10"
          >
            {{ t(n.kind) }}
          </text>
          <text
            :x="n.w / 2"
            :y="n.kind === 'group' ? 22 : n.h / 2 + 15"
            text-anchor="middle"
            font-size="14"
          >
            {{ n.label }}
          </text>
        </template>
      </g>
      <g v-for="e in wires" :key="e.id">
        <path
          :d="e.path"
          fill="none"
          stroke="#63798b"
          stroke-width="1.5"
          :stroke-dasharray="e.data.dashed ? '7 4' : undefined"
          marker-end="url(#tip)"
          :marker-start="e.data.bidirectional ? 'url(#tip)' : undefined"
        />
        <text :x="e.x" :y="e.y" text-anchor="middle" font-size="12">{{ e.label }}</text>
      </g>
    </svg>
  </div>
</template>

<style scoped>
.exporter {
  position: relative;
  font-size: 13px;
}
.exporter summary {
  cursor: pointer;
  padding: 7px;
}
.exporter .studio-bar {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: 25;
  width: 205px;
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: 0 6px 20px #0002;
}
</style>
