import { watch } from 'vue'
import { active } from '../../profiles/session'
import { canvasPrefix, decodeShapes, type Shape } from './artModel'

// Keep a local fallback for WebViews that deny clipboard writes.
let local: { text: string; shapes: Shape[]; localOnly: boolean } | undefined

watch(active, () => {
  local = undefined
})

export async function copyShapes(items: Shape[]) {
  const copy = {
    text: canvasPrefix + JSON.stringify(items),
    shapes: items.map((o) => ({ ...o })),
    localOnly: true,
  }

  local = copy

  try {
    await navigator.clipboard.writeText(copy.text)
    copy.localOnly = false
  } catch {
    // When the WebView denies access, the current profile can still paste.
  }
}

export function pastedShapes(data: DataTransfer | null) {
  const text = data?.getData('text/plain') ?? ''

  if (local && (local.localOnly || text === local.text)) {
    return local.shapes
  }

  return decodeShapes(text)
}
