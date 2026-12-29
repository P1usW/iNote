<script setup lang="ts">
import { ref, onMounted, nextTick } from 'vue'
import { useI18n } from 'vue-i18n'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { emitTo } from '@tauri-apps/api/event'
import { system } from '@/api'
import { Button } from '@/components/ui/button'
import { applySnapshot, session } from '../profiles/session'
import { useUiSounds } from '@/ui/sounds'
import { useMotion } from '@/ui/motion'
import { isMac } from './system'

const { t } = useI18n()
const body = ref('')
const input = ref<HTMLTextAreaElement>()
const error = ref('')
const saving = ref(false)
const id = crypto.randomUUID()
const win = getCurrentWindow()
let profile = ''

useMotion()
useUiSounds()

async function save() {
  if (!profile || saving.value || !body.value.trim()) {
    return
  }

  saving.value = true

  try {
    await system(profile, 'capture', { id, text: body.value })
    body.value = ''
    await win.destroy()
  } catch (e) {
    saving.value = false
    error.value = String(e)
  }
}

onMounted(async () => {
  try {
    const ctx = await system(null, 'quickContext')

    profile = ctx.profile
    applySnapshot({ ...session.value, active: profile, settings: ctx.settings })
    await win.setTitle(t('system.quick') + ' · iNote')
    await win.listen('quick-focus', () => input.value?.focus())
    await win.listen<{ id: string; profile: string }>(
      'desk-command',
      async ({ payload }) => {
        let problem

        try {
          if (profile !== payload.profile || saving.value) {
            throw 'sessionChanged'
          }

          if (body.value.trim()) {
            saving.value = true
            await system(profile, 'capture', { id, text: body.value })
            body.value = ''
          }
        } catch (e) {
          problem = String(e)
          error.value = problem
        } finally {
          saving.value = false
        }

        await emitTo('main', 'desk-answer', { id: payload.id, error: problem })
      },
    )
    await win.onCloseRequested((e) => {
      if (saving.value || (body.value.trim() && !window.confirm(t('system.discard')))) {
        e.preventDefault()
      }
    })
    await nextTick()
    input.value?.focus()
  } catch (e) {
    error.value = String(e)
  }
})
</script>

<template>
  <section class="flex h-screen flex-col gap-3 p-4" data-ui-sounds>
    <textarea
      ref="input"
      v-model="body"
      autofocus
      :readonly="saving"
      class="min-h-0 flex-1 resize-none rounded-md border p-3 text-sm outline-primary"
      :placeholder="t('system.placeholder')"
      @keydown="
        (e) => {
          if (!e.isComposing && e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
            e.preventDefault()
            save().catch(console.error)
          } else if (e.key === 'Escape' && !saving && !body) {
            win.destroy().catch(console.error)
          }
        }
      "
    />
    <div class="flex items-center justify-between gap-2">
      <small v-if="error" role="alert">{{ t('system.error') }} · {{ error }}</small>
      <small v-else>{{ t('system.inbox') }} · {{ isMac ? '⌘' : 'Ctrl + ' }}Enter</small>
      <Button :disabled="saving || !body.trim()" @click="save">{{ t('apply') }}</Button>
    </div>
  </section>
</template>
