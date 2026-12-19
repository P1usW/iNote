<script setup lang="ts">
import { ref } from 'vue'
import ArtEditor from './ArtEditor.vue'

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ change: [content: string] }>()
const editor = ref<InstanceType<typeof ArtEditor>>()

defineExpose({ read: () => editor.value?.read() ?? props.initial })
</script>

<template>
  <ArtEditor ref="editor" :initial="initial" slides @change="emit('change', $event)" />
</template>
