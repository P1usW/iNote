import { computed, ref, shallowRef, inject, type InjectionKey } from 'vue'
import type { LocationQuery } from 'vue-router'
import { readDraft, writeDraft, type DraftFile } from '@/api'
import { folderIndex } from '@/features/workspace/folders'
import { report } from '@/ui/feedback'

type Location = { profile: string; folder: string; name: string }

export function useDocument() {
  const query = shallowRef<LocationQuery>({})
  const failure = ref(false)
  const location = shallowRef<Location | null>(null)
  const editor = shallowRef<{ read(): string } | null>(null)
  const initial = ref('')
  const generation = ref(0)
  const conflict = ref(false)
  const latest = ref<DraftFile>()
  const uid = ref('')
  let version = ''
  const draft = ref('')
  const saved = ref('')
  const writing = ref(false)
  const status = computed(() =>
    failure.value || conflict.value
      ? 'system.error'
      : writing.value
        ? 'saving'
        : draft.value !== saved.value
          ? 'changed'
          : 'saved',
  )
  let timer: ReturnType<typeof setTimeout> | undefined
  let pending: Promise<void> = Promise.resolve()

  function change(text: string) {
    if (text === draft.value) {
      return
    }

    draft.value = text
    clearTimeout(timer)
    timer = setTimeout(() => flush().catch(report), 550)
  }

  function flush() {
    clearTimeout(timer)
    const target = location.value

    if (!target) {
      return pending
    }

    if (conflict.value) {
      return Promise.reject('externalConflict')
    }

    if (editor.value) {
      draft.value = editor.value.read()
    }

    const content = draft.value

    pending = pending
      .catch(() => {})
      .then(async () => {
        if (location.value !== target || saved.value === content) {
          return
        }

        writing.value = true

        try {
          version = await writeDraft(
            target.profile,
            target.folder,
            target.name,
            content,
            version,
          )
          saved.value = content
          initial.value = content
          failure.value = false

          const entry = folderIndex.value.byPath
            .get(target.folder)
            ?.documents.find((doc) => doc.name === target.name)

          if (entry) {
            entry.size = new TextEncoder().encode(content).byteLength
          }
        } catch (e) {
          failure.value = true

          if (String(e) === 'externalConflict' && location.value === target) {
            await checkExternal(true)
          }

          throw e
        } finally {
          writing.value = false
        }
      })

    return pending
  }

  function close() {
    clearTimeout(timer)
    conflict.value = false
    latest.value = undefined
    uid.value = ''
    editor.value = null
    location.value = null
    initial.value = draft.value = saved.value = ''
    pending = Promise.resolve()
  }

  function activate(target: Location, file: DraftFile) {
    failure.value = false
    clearTimeout(timer)
    initial.value = draft.value = saved.value = file.content
    uid.value = file.uid
    version = file.version
    location.value = target
    generation.value++
    conflict.value = false
    latest.value = undefined
  }

  async function checkExternal(force = false) {
    const target = location.value

    if (!target) {
      return
    }

    const before = version
    const next = await readDraft(target.profile, target.folder, target.name).catch(
      () => undefined,
    )

    if (location.value !== target || before !== version || next?.version === version) {
      return
    }

    if (
      !force &&
      next &&
      next.uid === uid.value &&
      draft.value === saved.value &&
      !writing.value &&
      !failure.value
    ) {
      activate(target, next)

      return
    }

    draft.value = editor.value?.read() ?? draft.value
    latest.value = next
    conflict.value = true
  }

  return {
    query,
    failure,
    focused: computed((): boolean => currentDocument.value?.uid.value === uid.value),
    location,
    editor,
    initial,
    status,
    activate,
    close,
    change,
    flush,
    generation,
    conflict,
    latest,
    draft,
    checkExternal,
    uid,
  }
}

export type EditorSession = ReturnType<typeof useDocument>
export const documentKey: InjectionKey<EditorSession> = Symbol('document')
export const ownDocument = () => inject(documentKey)!
export const currentDocument = shallowRef<EditorSession>()
export const documents = new Map<string, EditorSession>()
export async function flushLocal() {
  const errors = await Promise.allSettled(
    [...documents.values()].map((doc) => doc.flush()),
  )
  const failure = errors.find((result) => result.status === 'rejected')

  if (failure) {
    throw failure.reason
  }
}

export const activeDocument = {
  location: computed(() => currentDocument.value?.location.value),
  flush: () => currentDocument.value?.flush() ?? Promise.resolve(),
}
