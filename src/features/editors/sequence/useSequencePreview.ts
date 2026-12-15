import { ref, shallowRef, useId, watch, type Ref } from 'vue'
import { useObjectUrl } from '@vueuse/core'
import mermaid from 'mermaid'
import type { Settings } from '@/api'

interface PreviewError {
  message: string
  details?: string
  line?: string
}

export function useSequencePreview(source: Ref<string>, theme: Ref<Settings['theme']>) {
  const id = 'sequence-' + useId()
  const image = shallowRef<Blob>()
  const url = useObjectUrl(image)
  const hint = ref('')
  const error = shallowRef<PreviewError>()

  watch(
    theme,
    (mode) => {
      mermaid.initialize({
        startOnLoad: false,
        securityLevel: 'strict',
        suppressErrorRendering: true,
        theme: mode === 'dark' ? 'dark' : 'default',
        sequence: { useMaxWidth: false, diagramMarginX: 16 },
      })
    },
    { immediate: true },
  )

  watch(
    [source, theme],
    ([text], previous, onCleanup) => {
      let stale = false

      async function render() {
        const content = text.replace(/^[ \t]*%%.*$/gm, '').trim()

        error.value = undefined
        hint.value = ''

        if (!content || content === 'sequenceDiagram') {
          image.value = undefined
          hint.value = 'sequence.empty'

          return
        }

        try {
          if (mermaid.detectType(text) !== 'sequence') {
            image.value = undefined
            hint.value = 'sequence.unsupported'

            return
          }
        } catch {
          error.value = { message: 'sequence.missingHeader' }

          return
        }

        const { svg } = await mermaid.render(id, text)

        if (!stale) {
          image.value = new Blob([svg], { type: 'image/svg+xml' })
        }
      }

      const timer = setTimeout(
        () => {
          render().catch((cause) => {
            if (!stale) {
              const details = cause instanceof Error ? cause.message : String(cause)
              const line = details.match(/\bline (\d+)/i)?.[1]

              error.value = {
                message: line ? 'sequence.errorAt' : 'sequence.error',
                details,
                line,
              }
            }
          })
        },
        previous.length ? 300 : 0,
      )

      onCleanup(() => {
        stale = true
        clearTimeout(timer)
      })
    },
    { immediate: true },
  )

  return { url, hint, error }
}
