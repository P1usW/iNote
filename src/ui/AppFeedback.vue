<script setup lang="ts">
import { useRetained } from '@/ui/useRetained'
import { useI18n } from 'vue-i18n'
import { Check, X } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { activeDocument } from '@/features/editors/useDocument'
import { busy, dismissFeedback, error, errorText, notice, run } from './feedback'
import { input, prompt, usePageAction } from './pageActions'
import { playUiSound } from './sounds'

const { t } = useI18n()
const { location: doc, flush } = activeDocument
const execute = usePageAction()
const { shown: shown, release } = useRetained(prompt)

function onPromptOpenChange(isOpen: boolean) {
  if (!isOpen && !busy.value) {
    if (prompt.value && !prompt.value.editor) {
      playUiSound('close')
    }

    prompt.value = null
  }
}

function submit() {
  const current = prompt.value

  if (!current) {
    return
  }

  return execute(async () => {
    await flush()
    const destination = await current.submit(input.value.trim())

    prompt.value = null

    return destination
  }, current.replace)
}
</script>

<template>
  <Dialog :open="!!prompt" @update:open="onPromptOpenChange">
    <DialogContent v-if="shown" @close-auto-focus="release" :show-close-button="false">
      <form
        class="prompt-form"
        :data-ui-sounds="shown.editor ? undefined : ''"
        @submit.prevent="submit"
      >
        <DialogHeader>
          <DialogTitle>{{ shown.title }}</DialogTitle>
          <DialogDescription>{{ shown.description || t('name') }}</DialogDescription>
        </DialogHeader>
        <Input
          v-if="shown.text !== undefined"
          v-model="input"
          :aria-label="t('name')"
          autofocus
          maxlength="220"
        />
        <p v-if="error" role="alert" class="form-error">{{ errorText }}</p>
        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            data-sound="close"
            :disabled="busy"
            @click="prompt = null"
          >
            {{ t('cancel') }}
          </Button>
          <Button
            type="submit"
            :data-sound="shown.danger ? 'remove' : 'confirm'"
            :variant="shown.danger ? 'destructive' : 'default'"
            :disabled="busy || (shown.text !== undefined && !input.trim())"
          >
            {{ shown.confirm }}
          </Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
  <Transition name="float">
    <div
      v-if="(error && !prompt) || notice"
      class="toast"
      :data-ui-sounds="doc && error ? undefined : ''"
      :role="error ? 'alert' : 'status'"
    >
      <Check v-if="!error" />
      <span>{{ error ? errorText : notice }}</span>
      <Button v-if="error && doc" variant="outline" size="sm" @click="run(flush)">
        {{ t('retry') }}
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        :aria-label="t('close')"
        data-sound="dismiss"
        @click="dismissFeedback"
      >
        <X />
      </Button>
    </div>
  </Transition>
</template>
