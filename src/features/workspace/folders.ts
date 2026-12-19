import { computed, ref } from 'vue'
import { api, type Folder } from '@/api'
import { active, session } from '@/features/profiles/session'
import { indexFolders } from './folderModel'

export const folders = ref<Folder[]>([])

export const folderIndex = computed(() =>
  indexFolders(folders.value, session.value.settings.language),
)

export function itemCount(folder: Folder) {
  return (
    folder.documents.length + (folderIndex.value.children.get(folder.path)?.length ?? 0)
  )
}

export async function loadFolders() {
  const profile = active.value
  const result = profile ? await api(profile, { op: 'list' }) : []

  if (active.value === profile) {
    folders.value = result
  }
}
