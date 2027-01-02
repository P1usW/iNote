import { ref } from 'vue'
import type { Interval } from './activityModel'

export const widgets = [
  'calendar',
  'timeTracking',
  'timer',
  'recent',
  'diary',
  'finance',
  'library',
  'cards',
  'typing',
] as const
export type Widget = (typeof widgets)[number]
export const initialPrefs = () => ({
  id: 'prefs',
  auto: true,
  blocks: undefined as import('./dashboard').Block[] | undefined,
  allBoards: false,
  order: [...widgets],
  enabled: widgets.slice(0, 5),
})
export const todayPrefs = ref(initialPrefs())
export const running = ref<Interval>()
export const paused = ref<Interval>()
export const recovered = ref(false)
