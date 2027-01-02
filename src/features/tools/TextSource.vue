<script setup lang="ts">
import { ref, computed } from 'vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { folders } from '@/features/workspace/folders'
import { active } from '@/features/profiles/session'
import { api } from '@/api'
import { report } from '@/ui/feedback'
import { useKit } from './kit'

defineProps<{ documents?: boolean }>()
const emit = defineEmits<{ load: [text: string, name: string] }>()
const input = ref<HTMLInputElement>()
const { l } = useKit()
const docs = computed(() =>
  folders.value.flatMap((f) =>
    f.documents
      .filter((d) => /\.(md|mmd|json)$/i.test(d.name) && !d.name.endsWith('.pdf.json'))
      .map((d) => ({
        folder: f.path,
        name: d.name,
        value: d.uid,
        label: f.path + '/' + d.name,
      })),
  ),
)

async function load(file?: File, uid?: string) {
  const doc = docs.value.find((d) => d.value === uid)

  try {
    if (file && file.size > 10 * 1024 * 1024) {
      throw l('tooLarge')
    }

    const text = file
      ? new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer())
      : doc
        ? await api(active.value, { op: 'read', folder: doc.folder, name: doc.name })
        : await navigator.clipboard.readText()

    emit('load', text, file?.name ?? doc?.name ?? '')
  } catch (error) {
    report(error)
  } finally {
    if (input.value) {
      input.value.value = ''
    }
  }
}
</script>

<template>
  <div class="line">
    <button @click="load()">{{ l('pasteText') }}</button>
    <input
      ref="input"
      type="file"
      hidden
      @change="input?.files?.[0] && load(input.files[0])"
    />
    <button @click="input?.click()">{{ l('file') }}</button>
    <AppSelect
      v-if="documents"
      class="grow"
      :options="docs"
      model-value=""
      :placeholder="'iNote · ' + l('open')"
      :disabled="!docs.length"
      @change="load(undefined, $event)"
    />
  </div>
</template>
