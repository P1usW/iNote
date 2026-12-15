<script setup lang="ts">
import type { Profile } from '@/api'

defineProps<{ profile: Profile }>()
</script>

<template>
  <span class="avatar" aria-hidden="true">
    <img v-if="profile.avatar" :src="'data:image/png;base64,' + profile.avatar" alt="" />
    <template v-else>{{ Array.from(profile.login)[0]?.toUpperCase() }}</template>
  </span>
</template>

<style scoped>
.avatar img {
  width: 100%;
  height: 100%;
  border-radius: inherit;
  object-fit: cover;
}
</style>
