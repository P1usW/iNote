<script setup lang="ts">
import { computed, ref, defineAsyncComponent } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { extension, titleOf, writeDraft } from '@/api'
import { documentRoute, homeRoute } from '@/navigation'
import { folders, loadFolders } from '@/features/workspace/folders'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { documents, ownDocument } from './useDocument'
import { detached, mainCommand, reconcile } from '../workspace/tabs'
import { report } from '@/ui/feedback'

const doc = ownDocument()
const ConflictDiff = defineAsyncComponent(() => import('../tools/ConflictDiff.vue'))
const differences = ref(true)
const { t } = useI18n()
const router = useRouter()
const target = doc.location.value!
const open = ref(true)
const failure = ref('')
const folder = ref(
  folders.value.find((f) => f.path === target.folder)?.path ??
    folders.value[0]?.path ??
    '',
)
const name = ref(titleOf(target.name) + ' (' + t('system.copyName') + ')')
const pending = ref(false)
const options = computed(() => folders.value.map((f) => f.path))

async function resolve(copy: boolean) {
  if (pending.value) {
    return
  }

  pending.value = true

  try {
    if (copy) {
      await writeDraft(
        target.profile,
        folder.value,
        name.value + extension(target.name),
        doc.editor.value?.read() ?? doc.draft.value,
      )
    }

    await loadFolders()

    if (copy && detached) {
      await mainCommand('refresh')
    }

    const moved = folders.value
      .flatMap((f) => f.documents.map((d) => ({ ...d, folder: f.path })))
      .find((d) => d.uid === doc.uid.value)
    const next = doc.latest.value

    if (
      next &&
      next.uid === doc.uid.value &&
      moved?.folder === target.folder &&
      moved.name === target.name
    ) {
      doc.activate(target, next)
      await doc.checkExternal()
    } else {
      documents.delete(doc.uid.value)
      doc.close()
      await reconcile()
      await router.replace(
        moved ? documentRoute(moved.folder, moved.name) : homeRoute(target.folder),
      )
    }
  } catch (e) {
    failure.value = String(e)
    report(e)
  } finally {
    pending.value = false
  }
}

async function clipboard() {
  try {
    await navigator.clipboard.writeText(doc.editor.value?.read() ?? doc.draft.value)
  } catch (e) {
    failure.value = String(e)
  }
}
</script>

<template>
  <div class="flex items-center justify-between gap-3 px-6 pb-2 text-sm text-destructive">
    {{ t('mcp.conflict') }}
    <Button variant="outline" @click="open = true">{{ t('mcp.compare') }}</Button>
    <Dialog v-model:open="open">
      <DialogContent
        data-quiet
        class="sm:max-w-5xl max-h-[85vh] overflow-auto"
        :aria-describedby="undefined"
      >
        <DialogTitle>{{ t('mcp.conflict') }}</DialogTitle>
        <Button
          v-if="doc.latest.value"
          variant="outline"
          class="justify-self-start"
          @click="differences = !differences"
        >
          {{ t(differences ? 'kit.source' : 'kit.diff') }}
        </Button>
        <ConflictDiff
          v-if="open && differences && doc.latest.value"
          :mine="doc.draft.value"
          :theirs="doc.latest.value.content"
          :json="target.name.endsWith('.json')"
        />
        <div v-else class="grid grid-cols-2 gap-3 text-sm">
          <label>
            {{ t('mcp.mine') }}
            <textarea readonly :value="doc.draft.value" />
          </label>
          <label>
            {{ t('mcp.theirs') }}
            <textarea
              readonly
              :value="doc.latest.value?.content ?? t('errors.missingFile')"
            />
          </label>
        </div>
        <div class="flex gap-2">
          <AppSelect v-model="folder" :options="options" :aria-label="t('mcp.target')" />
          <Input v-model="name" :aria-label="t('name')" />
        </div>
        <p v-if="failure" class="text-destructive">{{ t('errors.' + failure) }}</p>
        <div class="flex flex-wrap gap-2">
          <Button :disabled="pending || !folder || !name.trim()" @click="resolve(true)">
            {{ t('mcp.copyDraft') }}
          </Button>
          <Button variant="outline" @click="clipboard">{{ t('mcp.copyText') }}</Button>
          <Button :disabled="pending" variant="outline" @click="resolve(false)">
            {{ t('mcp.reload') }}
          </Button>
          <Button variant="ghost" @click="open = false">{{ t('mcp.keep') }}</Button>
        </div>
      </DialogContent>
    </Dialog>
  </div>
</template>

<style scoped>
textarea {
  width: 100%;
  margin-top: 8px;
  min-height: 30vh;
  resize: vertical;
  user-select: text;
  padding: 10px;
  background: var(--muted);
  border-radius: 8px;
  white-space: pre-wrap;
}
</style>
