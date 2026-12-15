import { computed, ref, shallowRef } from 'vue'
import { api } from '@/api'
import { folderIndex } from '@/features/workspace/folders'
import { report } from '@/ui/feedback'

type Location = { profile: string; folder: string; name: string }

function useDocument() {
  const location = shallowRef<Location | null>(null)
  const editor = shallowRef<{ read(): string } | null>(null)
  const initial = ref('')
  const draft = ref('')
  const saved = ref('')
  const writing = ref(false)
  const status = computed(() =>
    writing.value ? 'saving' : draft.value !== saved.value ? 'changed' : 'saved',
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
          await api(target.profile, {
            op: 'save',
            folder: target.folder,
            name: target.name,
            content,
          })
          saved.value = content

          const entry = folderIndex.value.byPath
            .get(target.folder)
            ?.documents.find((doc) => doc.name === target.name)

          if (entry) {
            entry.size = new TextEncoder().encode(content).byteLength
          }
        } finally {
          writing.value = false
        }
      })

    return pending
  }

  function close() {
    clearTimeout(timer)
    editor.value = null
    location.value = null
    initial.value = draft.value = saved.value = ''
    pending = Promise.resolve()
  }

  function activate(target: Location, content: string) {
    initial.value = draft.value = saved.value = content
    location.value = target
  }

  return { location, editor, initial, status, activate, close, change, flush }
}

export const activeDocument = useDocument()
