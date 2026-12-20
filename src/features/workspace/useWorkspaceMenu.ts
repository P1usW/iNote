import { ref, shallowRef } from 'vue'
import { playUiSound } from '@/ui/sounds'

export function useWorkspaceMenu() {
  const menuOpen = ref(false)
  const point = shallowRef<{ getBoundingClientRect(): DOMRect }>()

  function contextMenu(event: MouseEvent) {
    playUiSound('menu')
    point.value =
      event.clientX || event.clientY
        ? { getBoundingClientRect: () => new DOMRect(event.clientX, event.clientY, 0, 0) }
        : undefined
    menuOpen.value = true
  }

  function updateMenu(open: boolean) {
    if (open) {
      playUiSound('menu')
    }

    if (open) {
      point.value = undefined
    }

    menuOpen.value = open
  }

  return { menuOpen, point, contextMenu, updateMenu }
}
