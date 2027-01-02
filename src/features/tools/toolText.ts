import { watch } from 'vue'
import { useRouter } from 'vue-router'
import { active } from '@/features/profiles/session'
import { personalRoute } from '@/navigation'

type Destination = 'json' | 'diff'
let pending: { destination: Destination; text: string; other: string } | undefined

watch(
  active,
  () => {
    pending = undefined
  },
  { flush: 'sync' },
)

// Keep transferred content out of history, URLs and persisted tool settings.
export function takeText(destination: Destination) {
  if (pending?.destination === destination) {
    const value = pending

    pending = undefined

    return value
  }
}

export function useSendText() {
  const router = useRouter()

  return async (destination: Destination, text: string, other = '') => {
    const transfer = { destination, text, other }

    pending = transfer

    try {
      const failure = await router.push(personalRoute(destination))

      if (failure && pending === transfer) {
        pending = undefined
      }
    } catch (error) {
      if (pending === transfer) {
        pending = undefined
      }

      throw error
    }
  }
}
