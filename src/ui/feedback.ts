import { computed, ref } from 'vue'
import { i18n } from '@/i18n'

export const error = ref('')
export const notice = ref('')
export const busy = ref(false)
export const errorText = computed(() => {
  const key = 'errors.' + error.value

  return i18n.global.te(key) ? i18n.global.t(key) : error.value
})

let running: Promise<unknown> = Promise.resolve()

export function report(cause: unknown) {
  notice.value = ''
  error.value = String(cause)
}

export function dismissFeedback() {
  error.value = ''
  notice.value = ''
}

export function waitForAction() {
  return busy.value ? running : Promise.resolve()
}

export async function run<T>(action: () => Promise<T>): Promise<T | undefined> {
  if (busy.value) {
    return
  }

  busy.value = true
  dismissFeedback()

  try {
    const result = action()

    running = result

    return await result
  } catch (cause) {
    report(cause)
  } finally {
    busy.value = false
  }
}
