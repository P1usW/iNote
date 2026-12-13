import { ref, shallowRef } from 'vue'
import { useRouter, type RouteLocationRaw } from 'vue-router'
import { dismissFeedback, run } from './feedback'

type PageAction = () => Promise<RouteLocationRaw | void>
type Prompt = {
  title: string
  description?: string
  text?: string
  confirm: string
  danger?: boolean
  editor?: boolean
  replace?: boolean
  submit(value: string): ReturnType<PageAction>
}

export const prompt = shallowRef<Prompt | null>(null)
export const input = ref('')

export function ask(options: Prompt) {
  dismissFeedback()
  input.value = options.text ?? ''
  prompt.value = options
}

export function usePageAction() {
  const router = useRouter()

  return async (action: PageAction, replace = false) => {
    const destination = await run(action)

    if (destination) {
      if (replace) {
        await router.replace(destination)
      } else {
        await router.push(destination)
      }
    }
  }
}
