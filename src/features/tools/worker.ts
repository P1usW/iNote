import { onUnmounted, ref, shallowRef } from 'vue'

export function useJob<T>() {
  const result = shallowRef<T>()
  const error = ref('')
  const pending = ref(false)
  let worker: Worker | undefined
  let timer: ReturnType<typeof setTimeout>

  function clear() {
    worker?.terminate()
    worker = undefined
    clearTimeout(timer)
    pending.value = false
    error.value = ''
    result.value = undefined
  }

  function start(data: object, ms = 2000) {
    clear()
    pending.value = true
    const w = (worker = new Worker(new URL('./dev.worker.ts', import.meta.url), {
      type: 'module',
    }))

    timer = setTimeout(() => {
      clear()
      error.value = 'timeout'
    }, ms)
    w.onmessage = ({ data }) => {
      if (worker === w) {
        clear()
        result.value = data.value
        error.value = data.error || ''
      }
    }

    w.onerror = () => {
      if (worker !== w) {
        return
      }

      clear()
      error.value = 'invalid'
    }

    w.postMessage(JSON.parse(JSON.stringify(data)))
  }

  onUnmounted(clear)

  return { result, error, pending, start, clear }
}
