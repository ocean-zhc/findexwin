export type SearchMode =
  | 'automatic'
  | 'meaning'
  | 'names'
  | 'content'
  | 'regex'
  | 'symbols'
  | 'query'
  | 'recent'

export type ResultKind =
  | 'screenshots'
  | 'images'
  | 'documents'
  | 'video'
  | 'audio'
  | 'code'
  | 'folders'
  | 'other'

export type MatchSource = 'meaning' | 'name' | 'content' | 'symbol' | 'recent'
export type Language = 'en' | 'zh-Hans'
export type ThemeMode = 'system' | 'light' | 'dark'
export type AppearanceStyle =
  | 'liquid-glass-clear'
  | 'liquid-glass'
  | 'frosted-clear'
  | 'frosted'
export type SurfaceKind = 'window' | 'panel'

export interface DiskIndexFilters {
  scope: string
  ext: string
  type: string
  kind: string
  size: string
  mtime: string
  git: string
  caseMode: 'smart' | 'sensitive' | 'insensitive'
  context: number
  boost: boolean
  near: string
  hideIgnored: boolean
}

export const DEFAULT_FILTERS: DiskIndexFilters = {
  scope: '',
  ext: '',
  type: '',
  kind: '',
  size: '',
  mtime: '',
  git: '',
  caseMode: 'smart',
  context: 2,
  boost: true,
  near: '',
  hideIgnored: false,
}

export interface MatchLineDto {
  line: number
  text: string
  colUtf16: number
  rangesUtf16: [number, number][]
  isDefinition: boolean
  before: string[]
  after: string[]
}

export interface SemanticHitDto {
  kind: string
  excerpt: string
  place: string | null
  segment: string
  loc: number | null
  locEnd: number | null
  focus: number | null
  size: number
  modified: number
  matchedMeaning: boolean
  matchedWords: boolean
  openTitle: string
  renderArgs: [string, number | null] | null
  info: Record<string, unknown>
}

export interface DiskIndexHitDto {
  kind: string
  size: number | null
  modified: number | null
  git: string | null
  matches: MatchLineDto[]
}

export interface CombinedResultDto {
  id: string
  path: string
  name: string
  folder: string
  kind: ResultKind
  sources: MatchSource[]
  mediaToken: string
  isWeakOnly: boolean
  semantic: SemanticHitDto | null
  file: DiskIndexHitDto | null
}

export interface DiskIndexStatusDto {
  entries: number | null
  dirs: number | null
  indexBytes: number | null
  contentDocs: number | null
  contentSegments: number | null
  contentBytes: number | null
  contentPending: number | null
  fullDiskAccess: boolean | null
  appFullDiskAccess: boolean | null
  statusError: string | null
  checkingStatus: boolean
  helperPath: string | null
  indexDir: string | null
}

export interface SessionSnapshot {
  generation: number
  revision: number
  query: string
  mode: SearchMode
  filters: DiskIndexFilters
  kindFilter: ResultKind | null
  sourceFilter: MatchSource | null
  selection: string | null
  navigated: boolean
  showWeaker: boolean
  hasMore: boolean
  weakerCount: number
  searching: boolean
  partial: boolean
  contentPending: number
  tookUs: number | null
  error: string | null
  encoder: string
  hasFolders: boolean
  hasCode: boolean
  recentSearches: string[]
  results: CombinedResultDto[]
  diskIndexStatus: DiskIndexStatusDto
}

export interface TextPreview {
  text: string
  truncated: boolean
  lineCount: number
}

export interface OpenWithApp {
  name: string
  path: string
  bundleId: string | null
  isDefault: boolean
}

export interface SettingsChangedEvent {
  language: Language
  theme: ThemeMode
  appearance?: AppearanceStyle
  hotkey: string | null
  folders: string[]
  codeFolders: string[]
  hasCode: boolean
}

export interface EditorOption {
  id: string
  name: string
  found?: boolean
}

export interface FolderEntry {
  path: string
  name?: string
  count?: number
  status?: string
  error?: string
  [key: string]: unknown
}

export interface WindowInfo {
  platform?: string
  language?: Language
  theme?: ThemeMode
  appearance?: AppearanceStyle
  folders?: string[]
  codeFolders?: string[]
  hasCode?: boolean
  hasDiskIndex?: boolean
  diskIndexHelperPath?: string | null
  diskIndexDir?: string | null
  hotkey?: string | null
  search?: { query: string; kind?: string | null } | null
  overlay?: string | null
  debugQuery?: string | null
  debugSettings?: boolean
  debugCopy?: boolean
  state?: AppRuntimeState
  version?: string
  [key: string]: unknown
}

export interface ShortcutConfigInfo {
  method: 'grab' | 'gnome' | 'kde' | 'by_hand' | string
  command?: string
}

export interface IndexHoursConfig {
  on: boolean
  start: number
  end: number
}

export type ModelSource = 'auto' | 'hf-mirror' | 'huggingface' | 'custom'

export interface ModelStateInfo {
  state: 'checking' | 'waiting' | 'downloading' | 'ready' | 'failed' | string
  bytes?: number
  total?: number
  source?: string
  mirror?: string
  switching?: boolean
  problem?: string
  message?: string
}

export interface ModelDownloadLinks {
  preferred: string
  hfMirror: string
  huggingface: string
  files: string[]
}

export interface ImportModelResult {
  cancelled?: boolean
  imported?: string[]
  missing?: string[]
  ready?: boolean
  folder?: string
}

export interface AppRuntimeState {
  line?: string
  progress?: number | null
  searchable?: number
  files?: number
  pending?: number
  unfinished?: number
  paused?: boolean
  measuring?: boolean
  activity?: string
  busy?: boolean
  indexing?: { done: number; total: number } | null
  leftOut?: Record<string, Record<string, number>>
  model?: ModelStateInfo
  update?: Record<string, unknown> | null
}

export interface ActivatedDevice {
  instanceId: string
  name: string
  activatedAt: string
  isCurrent: boolean
}

export interface LicenseStatus {
  state: 'active' | 'trial' | 'expired'
  unlocked: boolean
  environment: 'test' | 'live' | string
  key: string | null
  keyMasked: string | null
  productName: string | null
  customerEmail: string | null
  trialDaysTotal: number
  trialEndsAt: number
  trialRemainingSecs: number
  trialDaysRemaining: number
  offlineGrace: boolean
  activationsUsed: number
  activationsLimit: number
  devices: ActivatedDevice[]
  currentDeviceName: string
  lastValidatedAt: number | null
  lastError: string | null
  purchaseUrl: string
  canManageRemoteDevices: boolean
}

export interface TrayMenuState extends AppRuntimeState {
  hasFolders?: boolean
  hotkey?: string
  language?: Language
  theme?: ThemeMode
  appearance?: AppearanceStyle
  license?: LicenseStatus
  updateMenu?: { text: string; enabled: boolean } | null
}

export interface SettingsInfo {
  language?: Language
  theme?: ThemeMode
  appearance?: AppearanceStyle
  modelSource?: ModelSource
  modelMirrorUrl?: string
  hotkey: string
  shortcut: ShortcutConfigInfo
  canOpenAtLogin?: boolean
  openAtLogin?: boolean
  canChooseTrayClick?: boolean
  trayClick?: string
  canCenter?: boolean
  centered?: boolean
  processorOnly?: boolean
  folders: string[]
  skipped: string[]
  skipTypes: string[]
  indexHours: IndexHoursConfig
  code: {
    folders: string[]
    editors: EditorOption[]
    editor: string
  }
  storage: {
    models?: string
    modelsBytes?: number
    index?: string
    indexBytes?: number
    codeBytes?: number
    diskIndex?: string | null
    diskIndexBytes?: number
  }
  licenses?: boolean
  version?: string
  state?: AppRuntimeState
  debug?: boolean
}

export interface EstimateSubfolder {
  folder: string
  seconds?: number
  later_seconds?: number
  bytes?: number
  files?: Record<string, number>
  kind_seconds?: Record<string, number>
  empty?: boolean
  unreadable?: boolean
  left_out?: Record<string, number>
}

export interface EstimateAnswer {
  folder: string
  seconds?: number
  later_seconds?: number
  bytes?: number
  files?: Record<string, number>
  kind_seconds?: Record<string, number>
  subfolders?: EstimateSubfolder[]
  readable?: boolean
  calibrated?: boolean
  empty?: boolean
  failed?: boolean
  left_out?: Record<string, number>
}

export interface SetupInfo {
  setUp: boolean
  offered: string[]
  chosen: string[]
  skipped?: string[]
  codeOffered?: string[]
  hotkey: string
  hotkeyConflict?: string | null
  fullDiskAccess?: boolean | null
  shortcut?: ShortcutConfigInfo
  model?: ModelStateInfo
  state?: AppRuntimeState
  auto?: boolean
}

export interface RootSummary {
  path: string
  files: number
  indexed: number
  pending: number
  unfinished: number
  skipped: number
  failed: number
  missing?: boolean
  unreadable?: boolean
  kinds?: Record<string, number>
  skipped_reasons?: Record<string, number>
}

export interface DroppedPathInfo {
  path: string
  isDir: boolean
  parentDir: string
}

export interface WebsiteUpdateStatus {
  currentVersion: string
  latestVersion: string | null
  updateAvailable: boolean
  downloadUrl: string
  downloadFilename: string | null
  checked: boolean
  error: string | null
}
