import { ref } from 'vue'
import { api, type Folder } from '@/api'
import { active } from '@/features/profiles/session'

export const folders = ref<Folder[]>([])

export async function loadFolders() {
  const profile = active.value
  const result = profile ? await api(profile, { op: 'list' }) : []

  if (active.value === profile) {
    folders.value = result
  }
}
