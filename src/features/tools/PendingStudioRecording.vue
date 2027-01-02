<script setup lang="ts">
import { run } from '@/ui/feedback'
import { useKit } from './kit'
import { words as w } from './newTools'
import {
  pendingClip,
  studioTarget,
  voice,
  finishRecording,
  recoverRecording,
} from './recorder'

const { confirmRemove, l } = useKit()
</script>

<template>
  <div v-if="studioTarget && pendingClip && !voice.saving" class="panel">
    <p role="alert" class="bad">
      {{
        w(
          'Не удалось добавить запись в проект.',
          'Could not add the recording to the project.',
        )
      }}
    </p>
    <div class="line">
      <button class="primary" @click="run(finishRecording)">{{ l('save') }}</button>
      <button @click="run(() => recoverRecording(false))">
        {{ w('Сохранить исходную запись', 'Save original recording') }}
      </button>
      <button @click="confirmRemove(() => recoverRecording(true))">
        {{ l('remove') }}
      </button>
    </div>
  </div>
</template>
