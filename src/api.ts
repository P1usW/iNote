import { invoke } from '@tauri-apps/api/core'
import type { Item, RecordKind } from './features/tools/records'

export interface Profile {
  id: string
  login: string
  avatar: string | null
}
export type ToolId =
  | 'converter'
  | 'timer'
  | 'password'
  | 'qr'
  | 'json'
  | 'regex'
  | 'codec'
  | 'jwt'
  | 'http'
  | 'generator'
  | 'plot'
  | 'calendar'
  | 'diary'
  | 'finance'
  | 'contacts'
  | 'cards'
  | 'today'
  | 'timeTracking'
  | 'library'
  | 'typing'
export interface CalendarEvent {
  id: string
  title: string
  description: string
  start: string
  end: string
  allDay: boolean
  color: string
}
export type EventInput = Omit<CalendarEvent, 'id'>
export interface Settings {
  theme: 'light' | 'dark'
  language: 'ru' | 'en'
  fullscreen: boolean
  uiSounds: boolean
  uiAnimations: boolean
  remember: boolean
  autoCheckUpdates: boolean
}
export interface Snapshot {
  profiles: Profile[]
  favoriteTools: ToolId[]
  toolOrder: ToolId[]
  active: string | null
  settings: Settings
}
export type FolderView =
  'huge' | 'large' | 'medium' | 'small' | 'list' | 'table' | 'tiles' | 'content'
export interface FolderPreferences {
  view: FolderView
  sort: 'name' | 'date'
}
export interface DocumentEntry {
  uid: string
  openedAt: number | null
  name: string
  createdAt: number | null
  size: number
}
export interface Folder {
  path: string
  name: string
  createdAt: number | null
  pinned: boolean
  preferences: FolderPreferences
  documents: DocumentEntry[]
}
export interface WorkspaceItem {
  folder: string
  name?: string
}
export interface ItemProperties {
  name: string
  path: string
  size: number
  fileCount: number
  createdAt: number | null
}
export const defaults: Settings = {
  theme: 'light',
  language: 'ru',
  fullscreen: false,
  uiSounds: true,
  uiAnimations: true,
  remember: false,
  autoCheckUpdates: false,
}

type SessionAction =
  | { op: 'bootstrap' | 'logout' }
  | { op: 'login'; login: string }
  | { op: 'settings'; settings: Settings }
  | { op: 'deleteProfile'; id: string }
  | { op: 'setAvatar'; avatar: string | null }
  | { op: 'setToolFavorite'; tool: ToolId; favorite: boolean }
  | { op: 'setToolLayout'; toolOrder: ToolId[]; favoriteTools: ToolId[] }
type FileAction =
  | ({ op: 'reveal' } & WorkspaceItem)
  | { op: 'setFolderPinned'; folder: string; pinned: boolean }
  | { op: 'clear' }
  | { op: 'createFolder'; parent?: string; name: string }
  | { op: 'deleteFolder'; name: string }
  | { op: 'setFolderPreferences'; folder: string; preferences: FolderPreferences }
  | ({ op: 'moveItem'; destination: string | null } & WorkspaceItem)
  | { op: 'renameFolder'; name: string; to: string }
  | { op: 'createDocument' | 'deleteDocument'; folder: string; name: string }
  | { op: 'renameDocument'; folder: string; name: string; to: string }
  | { op: 'save'; folder: string; name: string; content: string }

export function api(
  profile: string,
  request: { op: 'todaySummary'; date: string; start: number; end: number },
): Promise<import('./features/tools/activityModel').Summary>
export function api(
  profile: string,
  request: { op: 'markOpened'; folder: string; name: string },
): Promise<number>
export function api<T extends Item>(
  profile: string,
  request: { op: 'listRecords'; kind: RecordKind },
): Promise<T[]>
export function api<T extends Item>(
  profile: string,
  request: { op: 'saveRecord'; kind: RecordKind; row: T },
): Promise<void>
export function api(
  profile: string,
  request: { op: 'deleteRecord'; kind: RecordKind; id: string },
): Promise<void>
export function api(profile: string | null, request: SessionAction): Promise<Snapshot>
export function api(
  profile: string,
  request: { op: 'listCalendarEvents'; start: string; end: string },
): Promise<CalendarEvent[]>
export function api(
  profile: string,
  request:
    | { op: 'createCalendarEvent'; event: EventInput }
    | { op: 'updateCalendarEvent'; id: string; event: EventInput },
): Promise<string>
export function api(
  profile: string,
  request: { op: 'deleteCalendarEvent'; id: string },
): Promise<void>
export function api(profile: string | null, request: { op: 'list' }): Promise<Folder[]>
export function api(
  profile: string | null,
  request: { op: 'read'; folder: string; name: string },
): Promise<string>
export function api(
  profile: string | null,
  request: { op: 'importZip' | 'exportZip' },
): Promise<true | null>
export function api(profile: string | null, request: FileAction): Promise<void>
export function api(
  profile: string | null,
  request: { op: 'properties' } & WorkspaceItem,
): Promise<ItemProperties>
export function api(
  profile: string | null,
  request: { op: 'exportFolder'; folder: string },
): Promise<string>
export function api(profile: string | null, request: { op: string }): Promise<unknown> {
  return invoke('workspace', { profile, request })
}

// Opens an http(s) link in the system browser. Rust validates the scheme.
export function openLink(url: string): Promise<void> {
  return invoke('open_link', { url })
}

export const documentKinds = {
  '.table.json': { label: 'table', create: 'table' },
  '.mind.json': { label: 'mind', create: 'mind' },
  '.canvas.json': { label: 'canvas', create: 'canvas' },
  '.gantt.json': { label: 'gantt', create: 'gantt' },
  '.erd.json': { label: 'erd', create: 'erd' },
  '.slides.json': { label: 'slides', create: 'slides' },
  '.md': { label: 'note', create: 'newNote' },
  '.inote.json': { label: 'diagram', create: 'newDiagram' },
  '.todo.json': { label: 'board', create: 'newBoard' },
  '.mmd': { label: 'sequenceDiagram', create: 'newSequence' },
} as const
export type DocumentExtension = keyof typeof documentKinds
const extensions = Object.keys(documentKinds) as DocumentExtension[]

export function extension(name: string): DocumentExtension {
  return extensions.find((ext) => name.endsWith(ext)) ?? '.md'
}

export const titleOf = (name: string) => name.slice(0, -extension(name).length)
