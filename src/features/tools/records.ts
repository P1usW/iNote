import { onMounted, shallowRef, ref } from 'vue'
import { api, compareRecord } from '@/api'
import { active } from '@/features/profiles/session'
import { report } from '@/ui/feedback'

export type RecordKind =
  | 'tournaments'
  | 'widget_preferences'
  | 'finance_accounts'
  | 'finance_budgets'
  | 'finance_schedules'
  | 'diary_photos'
  | 'diary_preferences'
  | 'tracking_preferences'
  | 'world_clocks'
  | 'recorder_preferences'
  | 'recordings'
  | 'active_time'
  | 'today_preferences'
  | 'time_projects'
  | 'time_entries'
  | 'library_items'
  | 'typing_results'
  | 'typing_texts'
  | 'typing_preferences'
  | 'timer_preferences'
  | 'diary_entries'
  | 'finance_settings'
  | 'finance_categories'
  | 'finance_transactions'
  | 'contacts'
  | 'language_decks'
  | 'language_cards'
  | 'http_collections'
  | 'http_requests'
  | 'http_environments'
  | 'http_variables'
export interface Item {
  id: string
  parent?: string
}
export function useRecords<T extends Item>(kind: RecordKind) {
  const profile = active.value!
  const rows = shallowRef<T[]>([])
  const ready = ref(false)
  const originals = new Map<string, T>()

  async function reload() {
    const items = await api<T>(profile, { op: 'listRecords', kind })

    if (profile === active.value) {
      originals.clear()

      for (const item of items) {
        originals.set(item.id, structuredClone(item))
      }

      rows.value = items
      ready.value = true
    }
  }

  onMounted(() => reload().catch(report))

  async function save(item: T) {
    const row = JSON.parse(JSON.stringify(item)) as T

    await compareRecord(profile, kind, row.id, originals.get(row.id), row)
    originals.set(row.id, structuredClone(row))

    if (profile === active.value) {
      rows.value = [row, ...rows.value.filter((i) => i.id !== row.id)]
    }
  }

  async function remove(id: string) {
    await compareRecord(profile, kind, id, originals.get(id), null)
    originals.delete(id)
    rows.value = rows.value.filter((i) => i.id !== id)
  }

  return { rows, ready, save, remove, reload }
}
