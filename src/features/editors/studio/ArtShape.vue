<script setup lang="ts">
import { computed } from 'vue'
import { words as w } from '@/i18n'
import { files } from './studio'
import type { Shape } from './artModel'

const props = defineProps<{ o: Shape }>()
const label = computed(() =>
  props.o.kind === 'file'
    ? '↗ ' + (files.value.find((d) => d.uid === props.o.link)?.title ?? w.value.missing)
    : props.o.text,
)
const rows = computed(() => label.value.split('\n').map((s) => s.split('|')))
const cols = computed(() => Math.max(...rows.value.map((r) => r.length)))
const lines = computed(() => {
  const width = Math.max(1, Math.floor((props.o.width - 20) / (props.o.size * 0.6)))

  return label.value.split('\n').flatMap((line) => {
    if (props.o.kind === 'code' || line.length <= width) {
      return [line]
    }

    const out: string[] = []

    while (line.length > width) {
      const split = line.lastIndexOf(' ', width)
      const limit = split > 0 ? split : width

      out.push(line.slice(0, limit))
      line = line.slice(limit).trimStart()
    }

    return [...out, line]
  })
})
</script>

<template>
  <g
    :transform="
      'translate(' +
      o.x +
      ' ' +
      o.y +
      ') rotate(' +
      o.angle +
      ' ' +
      o.width / 2 +
      ' ' +
      o.height / 2 +
      ')'
    "
  >
    <image
      v-if="o.kind === 'image'"
      :href="o.src"
      :width="o.width"
      :height="o.height"
      preserveAspectRatio="none"
    />
    <svg
      v-else-if="o.kind === 'pen' || o.kind === 'marker'"
      :width="o.width"
      :height="o.height"
      :viewBox="o.view"
      preserveAspectRatio="none"
      overflow="visible"
    >
      <polyline
        :points="o.points"
        :stroke="o.stroke"
        :stroke-width="o.size"
        :opacity="o.kind === 'marker' ? 0.42 : 1"
        stroke-linecap="round"
        stroke-linejoin="round"
        fill="none"
      />
    </svg>
    <g
      v-else-if="o.kind === 'line' || o.kind === 'arrow'"
      :stroke="o.stroke"
      stroke-width="3"
      fill="none"
    >
      <path :d="'M0 0 L' + o.width + ' ' + o.height" />
      <path
        v-if="o.kind === 'arrow'"
        :transform="
          'translate(' +
          o.width +
          ' ' +
          o.height +
          ') rotate(' +
          (Math.atan2(o.height, o.width) * 180) / Math.PI +
          ')'
        "
        d="M-14 -7 L0 0 L-14 7"
      />
    </g>
    <template v-else>
      <ellipse
        v-if="o.kind === 'ellipse'"
        :cx="o.width / 2"
        :cy="o.height / 2"
        :rx="o.width / 2"
        :ry="o.height / 2"
        :stroke="o.stroke"
        :fill="o.fill"
      />
      <path
        v-else-if="o.kind === 'triangle'"
        :d="
          'M' + o.width / 2 + ' 0 L' + o.width + ' ' + o.height + ' L0 ' + o.height + ' Z'
        "
        :stroke="o.stroke"
        :fill="o.fill"
      />
      <g v-else-if="o.kind === 'grid'">
        <g v-for="(row, i) in rows" :key="i">
          <g
            v-for="j in cols"
            :key="j"
            :transform="
              'translate(' +
              ((j - 1) * o.width) / cols +
              ' ' +
              (i * o.height) / rows.length +
              ')'
            "
          >
            <rect
              :width="o.width / cols"
              :height="o.height / rows.length"
              :fill="i ? 'white' : o.fill"
              :stroke="o.stroke"
              stroke-width=".6"
            />
            <text
              :font-size="o.size"
              :fill="o.stroke"
              x="6"
              :y="o.height / rows.length / 2 + o.size / 3"
            >
              {{ row[j - 1] }}
            </text>
          </g>
        </g>
      </g>
      <rect
        v-else
        :width="o.width"
        :height="o.height"
        :rx="o.kind === 'frame' ? 2 : 7"
        :fill="o.fill"
        :stroke="['text', 'note', 'code', 'file'].includes(o.kind) ? 'none' : o.stroke"
        :stroke-dasharray="o.kind === 'frame' ? '8 4' : undefined"
      />
      <svg v-if="o.kind !== 'grid'" :width="o.width" :height="o.height" overflow="hidden">
        <text
          :fill="o.stroke"
          :font-size="o.size"
          :font-family="o.kind === 'code' ? 'monospace' : 'Inter, sans-serif'"
          :font-weight="o.bold ? 700 : 400"
          style="white-space: pre"
        >
          <tspan
            v-for="(line, index) in lines"
            :key="index"
            x="10"
            :y="(index + 1) * o.size * 1.25 + 4"
          >
            {{ line }}
          </tspan>
        </text>
      </svg>
    </template>
  </g>
</template>
