import { invoke } from '@tauri-apps/api/core'
import { active } from '../profiles/session'
import type { Clip, Project } from './audioModel'

export type Shot = {
  id: string
  original: boolean
  at: number
  width: number
  height: number
}
export type Source = { target: 'monitor' | 'window' | 'portal'; id: number; name: string }
type MediaTask =
  | { op: 'list'; kind: 'screen' | 'audio' }
  | { op: 'delete'; id: string; kind: 'screen' | 'audio' }
  | { op: 'sources' }
  | { op: 'capture'; target: string; id: number; delay: number }
  | { op: 'image'; action: 'copy' | 'save'; data: string }
  | { op: 'history'; row: Shot; data: string }
  | { op: 'read'; id: string }
  | { op: 'save'; row: Project; new: boolean }
  | { op: 'import' | 'append'; id: string; asset: string; data?: string }
  | { op: 'decode' | 'discardRecording'; id: string; asset: string }
  | { op: 'saveRecording'; id: string; asset: string; ext: string }
  | { op: 'render'; id: string; clips: Clip[] }
  | { op: 'export'; id: string; from: number; to: number; quality: number; mp3: boolean }
export async function media<T = void>(profile: string, task: MediaTask) {
  if (profile !== active.value) {
    throw 'sessionChanged'
  }

  const result = await invoke<T>('studio', { profile, task })

  if (profile !== active.value) {
    throw 'sessionChanged'
  }

  return result
}
