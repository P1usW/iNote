import { ref, watch, computed, type Ref } from 'vue'
import { folders } from '../../workspace/folders'
import { activeDocument } from '../useDocument'
import { router } from '@/router'
import { documentRoute } from '@/navigation'
import { titleOf } from '@/api'
import { report } from '@/ui/feedback'
import './studio.css'

export const id = () => crypto.randomUUID() as string
export function useStudio<T extends object>(
  initial: string,
  change: (event: 'change', content: string) => void,
) {
  const model = ref(JSON.parse(initial)) as Ref<T>
  const first = JSON.stringify(model.value)

  function read() {
    const data = JSON.stringify(model.value)

    return data === first ? initial : data
  }

  const past = ref<string[]>([])
  const future = ref<string[]>([])
  let last = 0
  let restore: string | undefined

  watch(
    read,
    (content, previous) => {
      // Coalesce a single operation such as a pasted range into one undo entry.
      if (content !== restore) {
        if (Date.now() - last > 360) {
          past.value.push(previous)

          while (
            past.value.length > 1 &&
            (past.value.length > 50 ||
              past.value.reduce((sum, s) => sum + s.length, 0) > 24000000)
          ) {
            past.value.shift()
          }
        }

        last = Date.now()
        future.value = []
      }

      restore = undefined
      change('change', content)
    },
    { flush: 'pre' },
  )

  function travel(redo = false) {
    const src = redo ? future : past
    const dest = redo ? past : future
    const next = src.value.pop()

    if (next) {
      dest.value.push(read())
      restore = next
      model.value = JSON.parse(next)
      last = 0
    }
  }

  function beginStep() {
    last = 0
  }

  return { model, read, travel, past, future, beginStep }
}

export const files = computed(() =>
  folders.value
    .flatMap((f) =>
      f.documents.map((d) => ({
        uid: d.uid,
        folder: f.path,
        name: d.name,
        title: f.path + ' / ' + titleOf(d.name),
      })),
    )
    .filter(
      (d) =>
        d.name !== activeDocument.location.value?.name ||
        d.folder !== activeDocument.location.value?.folder,
    ),
)
export function openLinked(uid: string) {
  const target = files.value.find((d) => d.uid === uid)

  if (target) {
    return router.push(documentRoute(target.folder, target.name)).catch(report)
  }

  report('missingFile')
}

export function move<T>(arr: T[], i: number, step: number) {
  if (i + step >= 0 && i + step < arr.length) {
    const [entry] = arr.splice(i, 1)

    arr.splice(i + step, 0, entry)
  }
}
