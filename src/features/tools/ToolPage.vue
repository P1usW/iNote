<script setup lang="ts">
import { vTabMotion } from '@/ui/motion'
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { tools } from './registry'
import './tools.css'

const route = useRoute()
const { t } = useI18n()
const tool = computed(() => tools.find((item) => item.id === route.name))
</script>

<template>
  <section class="tool-scroll min-h-0 flex-1 overflow-y-auto">
    <div v-tab-motion="route.query.mode" class="kit">
      <header v-if="tool" class="line">
        <component :is="tool.icon" class="size-7 text-muted-foreground" />
        <h1>{{ t(tool.label) }}</h1>
        <slot name="actions" />
      </header>
      <slot />
    </div>
  </section>
</template>
