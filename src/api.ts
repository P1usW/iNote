import { invoke } from '@tauri-apps/api/core'
import type { Item, RecordKind } from './features/tools/records'

export interface Profile {
  id: string
  login: string
  avatar: string | null
}
export type ToolId =
  | 'diff'
  | 'formats'
  | 'recorder'
  | 'worldClock'
  | 'randomChoice'
  | 'screenStudio'
  | 'widgetCenter'
  | 'audioStudio'
  | 'tournaments'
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
export interface RepeatRule {
  frequency: 'day' | 'week' | 'month' | 'year'
  interval: number
  weekdays: number[]
  ordinal: number
  count?: number | null
  until?: string | null
}
export interface CalendarEvent {
  recurrence?: RepeatRule
  original?: string
  hasExceptions?: boolean
  exception?: boolean
  cancelled?: boolean
  reminders?: Reminder[]
  series?: string | null
  id: string
  title: string
  description: string
  start: string
  end: string
  allDay: boolean
  color: string
}
export type Reminder = {
  id: string
  minutes: number
  time?: string
  at?: string
  until?: number
  done: boolean
}
export type EventInput = Omit<CalendarEvent, 'id'> & {
  occurrences?: number
  repeatDays?: number
  applyToSeries?: boolean
  scope?: string
}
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
  externalRevision: number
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
  uid: string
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

export interface AgentGrant {
  expires?: number
  mode: 'none' | 'read' | 'add' | 'edit'
  delete: boolean
  formats: string[]
}
export interface AgentPolicy {
  approvals?: string[]
  sections: Record<string, AgentGrant>
  folders: Record<string, AgentGrant>
}
export type AgentClient = 'codex' | 'claudeCode' | 'claudeDesktop' | 'other'
export interface AgentConnection {
  id: string
  name: string
  client: AgentClient
  policy: AgentPolicy
  enabled: boolean
  connected: boolean
  managed: boolean
  lastUsed: number | null
}
export interface AgentActivity {
  id: string
  agent: string
  connection: string
  session: string
  at: number
  operation: string
  target: string
  task: string
  status: string
}
export interface AgentReview {
  before: unknown
  after: unknown
  changed: boolean
  token?: string
}
export interface AgentUndo {
  token: string
  changes: { target: string; before: unknown; after: unknown }[]
}
export interface AgentStatus {
  actions: AgentActivity[]
  enabled: boolean
  available: boolean
  command: string
  args: string[]
  paths: Record<AgentClient, string>
  connections: AgentConnection[]
  history: {
    at: number
    agent: string
    operation: string
    target: string
    success: boolean
  }[]
}
type AgentAction =
  | { type: 'decide'; id: string; approve: boolean; token?: string }
  | { type: 'clearHistory' }
  | { type: 'enable'; enabled: boolean }
  | {
      type: 'create'
      name: string
      client: AgentClient
      policy: AgentPolicy
      automatic: boolean
    }
  | { type: 'change'; name: string; id: string; policy: AgentPolicy }
  | { type: 'toggle'; id: string; enabled: boolean }
  | { type: 'rotate'; id: string; automatic: boolean }
  | { type: 'revoke'; id: string; cleanup: boolean }
  | { type: 'prepareUpdate' | 'cancelUpdate' }
type InspectAction = { type: 'review'; id: string }
type UndoAction = { type: 'undo'; ids: string[]; token?: string }
export function agents(profile: string, action: InspectAction): Promise<AgentReview>
export function agents(profile: string, action: UndoAction): Promise<AgentUndo>
export function agents(
  profile: string | null,
  action: { type: 'status' },
): Promise<AgentStatus>
export function agents(
  profile: string | null,
  action: AgentAction,
): Promise<{ id: string; snippet: string | null } | null>
export function agents(
  profile: string | null,
  action: AgentAction | InspectAction | UndoAction | { type: 'status' },
): Promise<unknown> {
  return invoke('workspace', { profile, request: { op: 'agents', action } })
}

export interface DraftFile {
  uid: string
  version: string
  content: string
}
export interface InboxNote {
  id: string
  text: string
  created: number
}
export interface TrashItem {
  id: string
  path: string
  document: boolean
  removed: number
  expires: number
  size: number
}
export type Source = 'document' | 'folder' | 'task' | 'contacts' | 'calendar' | 'diary'
export interface Hit {
  source: Source
  uid: string
  title: string
  path: string
  snippet: string
  date: string
  card: number | null
  page: number | null
}
export interface Preferences {
  days: number
  contacts: boolean
  calendar: boolean
  diary: boolean
}

type SystemRequests = {
  localState: [{ key: 'preferences' | 'layout' | 'widgets' }, unknown]
  saveLocal: [{ key: 'preferences' | 'layout' | 'widgets'; data: unknown }, null]
  inbox: [object, InboxNote[]]
  capture: [{ id: string; text: string }, null]
  quickContext: [object, { profile: string; settings: Settings }]
  convertEvent: [{ id: string; event: EventInput }, string]
  convertNote: [
    { id: string; folder: string; name: string; content: string; version?: string },
    null,
  ]
  trash: [object, TrashItem[]]
  restoreTrash: [{ id: string; destination?: string; rename: boolean }, string]
  purgeTrash: [{ ids: string[] }, null]
  expireTrash: [object, null]
  indexBatch: [object, boolean]
  search: [
    { query: string; source: Source | ''; folder: string; extension: string },
    Hit[],
  ]
}
export function system<K extends keyof SystemRequests>(
  profile: string | null,
  op: K,
  ...args: keyof SystemRequests[K][0] extends never ? [] : [SystemRequests[K][0]]
): Promise<SystemRequests[K][1]> {
  const request = { op, ...args[0] }

  return invoke('workspace', {
    profile,
    request:
      profile && ['restoreTrash', 'convertNote', 'convertEvent'].includes(op)
        ? { op: 'guarded', revision: observedRevision.get(profile) ?? 0, request }
        : request,
  })
}

export function readDraft(
  profile: string,
  folder: string,
  name: string,
): Promise<DraftFile> {
  return invoke('workspace', { profile, request: { op: 'readDraft', folder, name } })
}

export function writeDraft(
  profile: string,
  folder: string,
  name: string,
  content: string,
  version?: string,
): Promise<string> {
  return invoke('workspace', {
    profile,
    request: { op: version ? 'saveDraft' : 'copyDraft', folder, name, content, version },
  })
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

export function compareRecord<T extends Item>(
  profile: string,
  kind: RecordKind,
  id: string,
  previous: T | undefined,
  row: T | null,
): Promise<void> {
  const request = { op: 'compareRecord', kind, id, previous: previous ?? null, row }

  // Removing a parent can also delete child records created since it was read.
  return invoke('workspace', {
    profile,
    request:
      row === null
        ? { op: 'guarded', revision: observedRevision.get(profile) ?? 0, request }
        : request,
  })
}

export interface RecordChange {
  kind: RecordKind
  id: string
  previous: unknown
  row: unknown
}
export function batchRecords(profile: string, changes: RecordChange[]): Promise<void> {
  return invoke('workspace', {
    profile,
    request: {
      op: 'guarded',
      revision: observedRevision.get(profile) ?? 0,
      request: { op: 'recordBatch', changes },
    },
  })
}

export const observedRevision = new Map<string, number>()
export function api(
  profile: string,
  request: { op: 'diaryPhoto'; id: string; thumb: boolean },
): Promise<string>
export function api(
  profile: string,
  request: { op: 'previewRule'; start: string; rule: RepeatRule },
): Promise<string[]>
export function api(
  profile: string,
  request: { op: 'calendarExceptions' },
): Promise<CalendarEvent[]>
export function api(
  profile: string,
  request: { op: 'changeOccurrence'; id: string; scope: string },
): Promise<void>
export function api(profile: string, request: { op: 'revision' }): Promise<number>
export function api(
  profile: string,
  request: { op: 'recordings' },
): Promise<import('./features/tools/recorder').ClipInfo[]>
export function api(
  profile: string,
  request: { op: 'recordings'; id: string },
): Promise<import('./features/tools/recorder').Clip>
export function api(
  profile: string,
  request: { op: 'listReminders' },
): Promise<CalendarEvent[]>
export function api(
  profile: string,
  request: { op: 'resolveReminder'; id: string; rule: string; until?: number },
): Promise<void>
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
  const guarded = [
    'saveRecord',
    'deleteRecord',
    'changeOccurrence',
    'updateCalendarEvent',
    'resolveReminder',
    'deleteCalendarEvent',
    'setAvatar',
    'setToolFavorite',
    'setToolLayout',
    'setFolderPinned',
    'setFolderPreferences',
    'renameFolder',
    'renameDocument',
    'moveItem',
    'deleteFolder',
    'deleteDocument',
    'clear',
  ]

  if (profile && guarded.includes(request.op)) {
    return invoke('workspace', {
      profile,
      request: { op: 'guarded', revision: observedRevision.get(profile) ?? 0, request },
    })
  }

  return invoke('workspace', { profile, request })
}

// Opens an http(s) link in the system browser. Rust validates the scheme.
export function openLink(url: string): Promise<void> {
  return invoke('open_link', { url })
}

export const documentKinds = {
  '.notebook.json': { label: 'notebook', create: 'notebook' },
  '.pdf.json': { label: 'pdf', create: 'reader.import' },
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
