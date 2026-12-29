<script setup lang="ts">
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import SyncSettings from './SyncSettings.vue'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog'
import { Switch } from '@/components/ui/switch'
import { Tabs, TabsList, TabsTrigger, TabsContent } from '@/components/ui/tabs'
import { Sun, Moon, Download, Upload, Trash2, LogOut, BookOpen } from '@lucide/vue'
import type { Settings } from '@/api'
import { playUiSound } from '@/ui/sounds'
import license from '../../../LICENSE?raw'
import AgentSettings from './AgentSettings.vue'
import UpdateSetting from './UpdateSetting.vue'
import AutostartSetting from './AutostartSetting.vue'
import SystemSettings from '../system/SystemSettings.vue'
import { watch, nextTick } from 'vue'

const [licenseTitle, ...licenseParagraphs] = license.trim().split(/\r?\n\r?\n/)
const props = defineProps<{ settings: Settings; login?: string }>()
const emit = defineEmits<{
  update: [settings: Settings, key: keyof Settings, origin?: DOMRect]
  logout: []
  clear: []
  archive: [op: 'importZip' | 'exportZip']
}>()
const { t } = useI18n()
const route = useRoute()

watch(
  () => route.query.setting,
  async (key) => {
    if (typeof key !== 'string') {
      return
    }

    await nextTick()
    const label = t(key)
    const field = [
      ...document.querySelectorAll<HTMLElement>(
        '.settings-page .setting-row,.settings-page h3,.settings-page h2,.settings-page button',
      ),
    ].find((el) => el.textContent?.trim().startsWith(label))

    if (field) {
      field.scrollIntoView({ block: 'center' })
      field.classList.add('setting-match')
      setTimeout(() => field.classList.remove('setting-match'), 2000)
    }
  },
  { immediate: true, flush: 'post' },
)

function set<K extends keyof Settings>(key: K, value: Settings[K], origin?: DOMRect) {
  emit('update', { ...props.settings, [key]: value }, key, origin)
}
</script>

<template>
  <section class="page settings-page">
    <h1>{{ t('settings') }}</h1>
    <Tabs
      :key="String(route.query.tab)"
      :default-value="
        ['sync', 'account', 'agents', 'data'].includes(String(route.query.tab))
          ? String(route.query.tab)
          : 'general'
      "
      @update:model-value="playUiSound('tab')"
    >
      <TabsList class="max-w-full flex-wrap justify-start !h-auto">
        <TabsTrigger value="general">{{ t('general') }}</TabsTrigger>
        <template v-if="login">
          <TabsTrigger value="account">{{ t('account') }}</TabsTrigger>
          <TabsTrigger value="data">{{ t('data') }}</TabsTrigger>
          <TabsTrigger value="agents">{{ t('mcp.title') }}</TabsTrigger>
        </template>
        <TabsTrigger value="sync">{{ t('sync.title') }}</TabsTrigger>
      </TabsList>
      <TabsContent value="sync"><SyncSettings /></TabsContent>
      <TabsContent v-if="login" value="agents"><AgentSettings /></TabsContent>
      <TabsContent value="general">
        <div class="setting-row">
          <span>{{ t('theme') }}</span>
          <div class="segments">
            <Button
              v-for="value in ['light', 'dark'] as const"
              :key="value"
              size="sm"
              data-sound="theme"
              :variant="settings.theme === value ? 'secondary' : 'ghost'"
              @click="
                settings.theme !== value &&
                set(
                  'theme',
                  value,
                  ($event.currentTarget as HTMLElement).getBoundingClientRect(),
                )
              "
            >
              <component :is="value === 'light' ? Sun : Moon" />
              {{ t(value) }}
            </Button>
          </div>
        </div>
        <div class="setting-row">
          <label for="lang">{{ t('language') }}</label>
          <AppSelect
            id="lang"
            :model-value="settings.language"
            @change="set('language', $event as Settings['language'])"
            :options="[
              { value: 'ru', label: 'Русский' },
              { value: 'en', label: 'English' },
            ]"
          />
        </div>
        <div class="setting-row">
          <label for="full">{{ t('fullscreen') }}</label>
          <Switch
            id="full"
            :model-value="settings.fullscreen"
            @update:model-value="set('fullscreen', $event)"
          />
        </div>
        <div class="setting-row">
          <div>
            <label for="ui-animations">{{ t('uiAnimations') }}</label>
            <p id="ui-animations-hint">{{ t('uiAnimationsHint') }}</p>
          </div>
          <Switch
            id="ui-animations"
            aria-describedby="ui-animations-hint"
            :model-value="settings.uiAnimations"
            @update:model-value="set('uiAnimations', $event)"
          />
        </div>
        <div class="setting-row">
          <div>
            <label for="ui-sounds">{{ t('uiSounds') }}</label>
            <p id="ui-sounds-hint">{{ t('uiSoundsHint') }}</p>
          </div>
          <Switch
            id="ui-sounds"
            aria-describedby="ui-sounds-hint"
            :model-value="settings.uiSounds"
            @update:model-value="set('uiSounds', $event)"
          />
        </div>
        <AutostartSetting />
        <SystemSettings />
        <UpdateSetting
          :auto-check="settings.autoCheckUpdates"
          @update:auto-check="set('autoCheckUpdates', $event)"
        />
        <div class="setting-row">
          <span>{{ t('license') }}</span>
          <Dialog @update:open="!$event && playUiSound('close')">
            <DialogTrigger as-child>
              <Button variant="outline" data-sound="dialog">
                <BookOpen />
                MIT
              </Button>
            </DialogTrigger>
            <DialogContent class="sm:max-w-2xl" :aria-describedby="undefined">
              <DialogHeader>
                <DialogTitle>{{ licenseTitle }}</DialogTitle>
              </DialogHeader>
              <div
                lang="en"
                tabindex="0"
                class="flex max-h-[65vh] flex-col gap-3 overflow-auto pr-2 leading-relaxed select-text"
              >
                <p v-for="paragraph in licenseParagraphs" :key="paragraph">
                  {{ paragraph }}
                </p>
              </div>
            </DialogContent>
          </Dialog>
        </div>
      </TabsContent>
      <TabsContent value="account">
        <div class="setting-row">
          <span>{{ t('login') }}</span>
          <strong>{{ login }}</strong>
        </div>
        <div class="setting-row">
          <div>
            <label for="remember">{{ t('remember') }}</label>
            <p>{{ t('rememberHint') }}</p>
          </div>
          <Switch
            id="remember"
            :model-value="settings.remember"
            @update:model-value="set('remember', $event)"
          />
        </div>
        <Button class="mt-5" variant="outline" @click="emit('logout')">
          <LogOut />
          {{ t('logout') }}
        </Button>
      </TabsContent>
      <TabsContent value="data">
        <div class="setting-section">
          <h2>{{ t('archive') }}</h2>
          <p>{{ t('archiveHint') }}</p>
          <div class="actions">
            <Button variant="outline" @click="emit('archive', 'importZip')">
              <Upload />
              {{ t('importZip') }}
            </Button>
            <Button variant="outline" @click="emit('archive', 'exportZip')">
              <Download />
              {{ t('exportZip') }}
            </Button>
          </div>
        </div>
        <Button
          class="mt-5"
          variant="destructive"
          data-sound="caution"
          @click="emit('clear')"
        >
          <Trash2 />
          {{ t('clear') }}
        </Button>
      </TabsContent>
    </Tabs>
  </section>
</template>
