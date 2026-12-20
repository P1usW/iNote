import { shallowRef, watch, type Ref } from 'vue'

// Separate the open flag from the data needed by the portal during its exit.
export function useRetained<T>(source: Readonly<Ref<T | undefined | null>>) {
  const shown = shallowRef<T>()

  watch(
    source,
    (value) => {
      if (value != null) {
        shown.value = value
      }
    },
    { immediate: true, flush: 'sync' },
  )

  function release() {
    if (source.value == null) {
      shown.value = undefined
    }
  }

  return { shown, release }
}
