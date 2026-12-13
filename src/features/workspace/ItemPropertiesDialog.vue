<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy, FolderOpen } from '@lucide/vue'
import { documentKinds, extension, type ItemProperties } from '@/api'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { run } from '@/ui/feedback'

const props = defineProps<{ properties: ItemProperties; documentName?: string }>()
const emit = defineEmits<{ close: []; reveal: [] }>()
const { t, locale } = useI18n()
const copied = ref(false)
const size = computed(() => {
  const units = ['byte', 'kilobyte', 'megabyte', 'gigabyte']
  let value = props.properties.size
  let index = 0

  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index++
  }

  return new Intl.NumberFormat(locale.value, {
    style: 'unit',
    unit: units[index],
    unitDisplay: 'short',
    maximumFractionDigits: 2,
  }).format(value)
})
const created = computed(() =>
  props.properties.createdAt === null
    ? t('unavailable')
    : new Intl.DateTimeFormat(locale.value, {
        dateStyle: 'medium',
        timeStyle: 'short',
      }).format(props.properties.createdAt),
)

function copyPath() {
  return run(async () => {
    await navigator.clipboard.writeText(props.properties.path)
    copied.value = true
  })
}
</script>

<template>
  <Dialog
    open
    @update:open="
      (open) => {
        if (!open) {
          emit('close')
        }
      }
    "
  >
    <DialogContent data-ui-sounds :aria-describedby="undefined">
      <DialogHeader>
        <DialogTitle>{{ t('itemProperties') }}</DialogTitle>
      </DialogHeader>
      <dl class="item-properties">
        <dt>{{ t('name') }}</dt>
        <dd>{{ properties.name }}</dd>
        <dt>{{ t('fileType') }}</dt>
        <dd>
          {{
            t(documentName ? documentKinds[extension(documentName)].label : 'folderType')
          }}
        </dd>
        <dt>{{ t('storagePath') }}</dt>
        <dd>
          <span>{{ properties.path }}</span>
          <div class="path-actions">
            <Button
              size="icon-xs"
              variant="outline"
              :title="t('copyPath')"
              data-sound="copy"
              :aria-label="t('copyPath')"
              @click="copyPath"
            >
              <component :is="copied ? Check : Copy" />
            </Button>
            <Button
              size="icon-xs"
              variant="outline"
              :title="t('revealItem')"
              :aria-label="t('revealItem')"
              @click="emit('reveal')"
            >
              <FolderOpen />
            </Button>
          </div>
        </dd>
        <dt>{{ t('fileSize') }}</dt>
        <dd>{{ size }}</dd>
        <dt>{{ t('fileCount') }}</dt>
        <dd>{{ properties.fileCount }}</dd>
        <dt>{{ t('dateCreated') }}</dt>
        <dd>{{ created }}</dd>
      </dl>
    </DialogContent>
  </Dialog>
</template>
