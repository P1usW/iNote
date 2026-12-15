import { active } from '@/features/profiles/session'
import { folders } from '@/features/workspace/folders'
import type { ToolId } from '@/api'

export function personalRoute(name: 'profile' | ToolId = 'profile') {
  return { name, params: { profile: active.value! } }
}

export function folderRoute(folder: string) {
  return { name: 'folder', params: { profile: active.value!, folder } }
}

export function documentRoute(folder: string, name: string) {
  return { name: 'document', params: { profile: active.value!, folder, name } }
}

export function homeRoute(preferredFolder?: string) {
  if (!active.value) {
    return { name: 'login' }
  }

  const folder = folders.value.find((f) => f.name === preferredFolder) ?? folders.value[0]

  return folder ? folderRoute(folder.name) : { name: 'home' }
}
