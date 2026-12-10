<script setup lang="ts">
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import mark from '@/assets/mark.svg'
import { error } from './feedback'

const router = useRouter()
const { t } = useI18n()
</script>

<template>
  <div class="loading">
    <img :src="mark" alt="iNote" />
    <span>{{ t('loading') }}</span>
    <Button
      v-if="$route.name === 'startup' || error"
      @click="router.replace({ name: 'home' })"
    >
      {{ t('retry') }}
    </Button>
  </div>
</template>
