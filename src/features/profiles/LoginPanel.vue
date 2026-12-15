<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Download, Trash2, HardDrive, Settings2 } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import type { Profile } from '@/api'
import ProfileAvatar from './ProfileAvatar.vue'
import { appVersion, availableVersion } from '@/features/settings/updates'
import mark from '@/assets/mark.svg'

defineProps<{ profiles: Profile[] }>()
const emit = defineEmits<{
  login: [login: string]
  remove: [profile: Profile]
  settings: []
}>()
const name = ref('')
const { t } = useI18n()
</script>

<template>
  <main class="login-layout">
    <aside class="login-cover">
      <div class="brand">
        <img :src="mark" alt="" />
        iNote
      </div>
      <div class="notebook-art" aria-hidden="true">
        <div class="back-book"></div>
        <div class="front-book">
          <span class="book-binding"></span>
          <span class="book-label">
            <i></i>
            <i></i>
            <i></i>
          </span>
          <span class="book-band"></span>
        </div>
      </div>
      <div class="cover-foot">
        <HardDrive :size="16" />
        {{ t('local') }}
        <span class="ml-auto tabular-nums">v{{ appVersion }}</span>
      </div>
    </aside>
    <section class="login-main">
      <div class="login-settings actions">
        <Button
          v-if="availableVersion"
          data-sound="updateAvailable"
          variant="outline"
          size="sm"
          @click="emit('settings')"
        >
          <Download />
          {{ t('updateAvailable', { version: availableVersion }) }}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          :aria-label="t('settings')"
          :title="t('settings')"
          @click="emit('settings')"
        >
          <Settings2 />
        </Button>
      </div>
      <div class="login-inner">
        <h1>{{ t('loginTitle') }}</h1>
        <p class="muted">{{ t('loginHint') }}</p>
        <form @submit.prevent="emit('login', name)">
          <label for="login">{{ t('login') }}</label>
          <Input
            id="login"
            v-model="name"
            autofocus
            autocomplete="username"
            maxlength="80"
            :placeholder="t('username')"
          />
          <Button class="login-submit" data-sound="login" :disabled="!name.trim()">
            {{ t('enter') }}
            <ArrowRight />
          </Button>
        </form>
        <section v-if="profiles.length" class="recent">
          <h2>{{ t('savedProfiles') }}</h2>
          <div v-for="p in profiles" :key="p.id" class="recent-row">
            <button class="user-link" data-sound="login" @click="emit('login', p.login)">
              <ProfileAvatar :profile="p" />
              {{ p.login }}
            </button>
            <Button
              size="icon-sm"
              variant="ghost"
              :title="t('deleteProfile')"
              data-sound="caution"
              :aria-label="t('deleteProfile') + ' ' + p.login"
              @click="emit('remove', p)"
            >
              <Trash2 />
            </Button>
          </div>
        </section>
      </div>
    </section>
  </main>
</template>
