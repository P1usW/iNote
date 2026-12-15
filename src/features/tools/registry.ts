import { computed } from 'vue'
import { CalendarDays } from '@lucide/vue'
import type { ToolId } from '@/api'
import { session } from '@/features/profiles/session'

export const tools = [
  {
    id: 'calendar' satisfies ToolId,
    label: 'calendar.title',
    icon: CalendarDays,
    page: () => import('./calendar/CalendarPage.vue'),
  },
] as const

export const favoriteTools = computed(() =>
  tools.filter((tool) => session.value.favoriteTools.includes(tool.id)),
)
