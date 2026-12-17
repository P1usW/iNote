import { watch, reactive } from 'vue'
import { active } from '@/features/profiles/session'

export const secrets = reactive(new Map<string, string>())
watch(active, () => secrets.clear(), { flush: 'sync' })
