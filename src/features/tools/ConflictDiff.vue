<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import DiffView from './DiffView.vue'
import './tools.css'

const props = defineProps<{ mine: string; theirs: string; json?: boolean }>()
const { t } = useI18n()
const options = ref({ spaces: false, fold: false, json: !!props.json })
</script>

<template>
  <div class="kit conflict-diff" data-quiet>
    <div class="line">
      <strong class="grow">{{ t('mcp.mine') }}</strong>
      <strong class="grow">{{ t('mcp.theirs') }}</strong>
    </div>
    <div class="line">
      <label v-for="key in ['spaces', 'fold', 'json'] as const" :key="key">
        <input v-model="options[key]" type="checkbox" />
        {{ t('kit.diff_' + key) }}
      </label>
    </div>
    <DiffView :left="mine" :right="theirs" v-model="options" />
  </div>
</template>

<style scoped>
.conflict-diff {
  padding: 0;
  gap: 8px;
  min-width: 0;
}
.conflict-diff :deep(.changes) {
  max-height: 34vh;
}
</style>
