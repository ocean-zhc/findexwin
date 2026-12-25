import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  DEFAULT_FILTERS,
  type AppearanceStyle,
  type CombinedResultDto,
  type DroppedPathInfo,
  type EstimateAnswer,
  type DiskIndexFilters,
  type Language,
  type LicenseStatus,
  type MatchSource,
  type OpenWithApp,
  type ResultKind,
  type RootSummary,
  type SearchMode,
  type SessionSnapshot,
  type SettingsChangedEvent,
  type SettingsInfo,
  type SetupInfo,
  type SurfaceKind,
  type TextPreview,
  type ThemeMode,
  type TrayMenuState,
  type WebsiteUpdateStatus,
  type WindowInfo,
} from './types'

export function isTauriRuntime(): boolean {
  return (
    typeof window !== 'undefined' &&
    '__TAURI_INTERNALS__' in window
  )
}

export function isWindowsHost(): boolean {
  return typeof navigator !== 'undefined' && /Win/i.test(navigator.platform || navigator.userAgent || '')
}

export function isMacHost(): boolean {
  return typeof navigator !== 'undefined' && /Mac/i.test(navigator.platform || navigator.userAgent || '')
}

export function mediaUrl(kind: 'thumb' | 'file', token: string, size?: number): string {
  if (!isTauriRuntime()) {
    return '/findex-app-icon.png'
  }
  const base = isWindowsHost() ? 'http://findex-media.localhost' : 'findex-media://localhost'
  const query = kind === 'thumb' && size ? `?size=${Math.round(size)}` : ''
  return `${base}/${kind}/${encodeURIComponent(token)}${query}`
}

// Browser preview mock state used strictly when running outside Tauri webview (e.g. standalone Vite QA).
const MOCK_RESULTS: CombinedResultDto[] = [
  {
    id: '/Users/demo/Documents/Q4-Architecture-Review.pdf',
    path: '/Users/demo/Documents/Q4-Architecture-Review.pdf',
    name: 'Q4-Architecture-Review.pdf',
    folder: '~/Documents',
    kind: 'documents',
    sources: ['meaning', 'name'],
    mediaToken: 'mock-pdf-1',
    isWeakOnly: false,
    semantic: {
      kind: 'pdf',
      excerpt: 'Latency budget stays constant O(1) by restricting glass shaders to chrome and overlay containers.',
      place: 'p. 4',
      segment: 'page',
      loc: 4,
      locEnd: 4,
      focus: null,
      size: 2_480_000,
      modified: Math.floor(Date.now() / 1000) - 3600 * 5,
      matchedMeaning: true,
      matchedWords: false,
      openTitle: 'Q4-Architecture-Review.pdf',
      renderArgs: ['/Users/demo/Documents/Q4-Architecture-Review.pdf', 4],
      info: {},
    },
    file: {
      kind: 'file',
      size: 2_480_000,
      modified: Math.floor(Date.now() / 1000) - 3600 * 5,
      git: null,
      matches: [],
    },
  },
  {
    id: '/Users/demo/Projects/Findex/core/shell/src-tauri/src/session.rs',
    path: '/Users/demo/Projects/Findex/core/shell/src-tauri/src/session.rs',
    name: 'session.rs',
    folder: '~/Projects/Findex/core/shell/src-tauri/src',
    kind: 'code',
    sources: ['content', 'name'],
    mediaToken: 'mock-rs-1',
    isWeakOnly: false,
    semantic: null,
    file: {
      kind: 'file',
      size: 48_320,
      modified: Math.floor(Date.now() / 1000) - 1800,
      git: 'modified',
      matches: [
        {
          line: 142,
          text: 'pub fn compute_rrf_score(semantic_rank: Option<usize>, disk_index_rank: Option<usize>) -> f64 {',
          colUtf16: 7,
          rangesUtf16: [[7, 24]],
          isDefinition: true,
          before: ['/// Combines semantic and DiskIndex hits using Reciprocal Rank Fusion (k=60).'],
          after: ['    let mut score = 0.0;'],
        },
        {
          line: 146,
          text: '    if let Some(rank) = disk_index_rank { score += 1.0 / (60.0 + (rank + 1) as f64); }',
          colUtf16: 4,
          rangesUtf16: [[24, 36]],
          isDefinition: false,
          before: [],
          after: [],
        },
      ],
    },
  },
  {
    id: '/Users/demo/Desktop/Screen Shot Liquid Glass UI.png',
    path: '/Users/demo/Desktop/Screen Shot Liquid Glass UI.png',
    name: 'Screen Shot Liquid Glass UI.png',
    folder: '~/Desktop',
    kind: 'screenshots',
    sources: ['meaning'],
    mediaToken: 'mock-shot-1',
    isWeakOnly: false,
    semantic: {
      kind: 'screenshot',
      excerpt: 'Findex search toolbar with category filters and WebGL2 refraction chrome.',
      place: null,
      segment: 'image',
      loc: null,
      locEnd: null,
      focus: null,
      size: 1_240_500,
      modified: Math.floor(Date.now() / 1000) - 86400 * 2,
      matchedMeaning: true,
      matchedWords: false,
      openTitle: 'Screen Shot Liquid Glass UI.png',
      renderArgs: null,
      info: {},
    },
    file: null,
  },
  {
    id: '/Users/demo/Movies/demo-keynote-clip.mp4',
    path: '/Users/demo/Movies/demo-keynote-clip.mp4',
    name: 'demo-keynote-clip.mp4',
    folder: '~/Movies',
    kind: 'video',
    sources: ['meaning', 'recent'],
    mediaToken: 'mock-vid-1',
    isWeakOnly: false,
    semantic: {
      kind: 'video',
      excerpt: 'Speaker explains how instant filename search pairs with local semantic embeddings.',
      place: '0:42',
      segment: 'frame',
      loc: 42,
      locEnd: 58,
      focus: 45,
      size: 84_200_000,
      modified: Math.floor(Date.now() / 1000) - 86400 * 5,
      matchedMeaning: true,
      matchedWords: false,
      openTitle: 'demo-keynote-clip.mp4',
      renderArgs: ['/Users/demo/Movies/demo-keynote-clip.mp4', 45],
      info: { duration: 185 },
    },
    file: {
      kind: 'file',
      size: 84_200_000,
      modified: Math.floor(Date.now() / 1000) - 86400 * 5,
      git: null,
      matches: [],
    },
  },
  {
    id: '/Users/demo/Documents/07SiYuan/data/assets/network-asset-68747470733a2f2f766c6f6f6b2d646f632e70616765732e6465762f7069632f3372642d68616979616e2e706e67236c6f676f23626f72646572-20251016112413-23s0zxw.png',
    path: '/Users/demo/Documents/07SiYuan/data/assets/network-asset-68747470733a2f2f766c6f6f6b2d646f632e70616765732e6465762f7069632f3372642d68616979616e2e706e67236c6f676f23626f72646572-20251016112413-23s0zxw.png',
    name: 'network-asset-68747470733a2f2f766c6f6f6b2d646f632e70616765732e6465762f7069632f3372642d68616979616e2e706e67236c6f676f23626f72646572-20251016112413-23s0zxw.png',
    folder: '~/Documents/07SiYuan/data/assets',
    kind: 'images',
    sources: ['content'],
    mediaToken: 'mock-long-png-1',
    isWeakOnly: false,
    semantic: null,
    file: {
      kind: 'file',
      size: 34_100,
      modified: Math.floor(Date.now() / 1000) - 86400 * 12,
      git: null,
      matches: [],
    },
  },
]

let mockSnapshot: SessionSnapshot = {
  generation: 1,
  revision: 1,
  query: '',
  mode: 'automatic',
  filters: { ...DEFAULT_FILTERS },
  kindFilter: null,
  sourceFilter: null,
  selection: null,
  navigated: false,
  showWeaker: false,
  hasMore: false,
  weakerCount: 1,
  searching: false,
  partial: false,
  contentPending: 0,
  tookUs: 1840,
  error: null,
  encoder: 'EmbeddingGemma 2',
  hasFolders: true,
  hasCode: true,
  recentSearches: ['docker easyconnect', 'person', 'nobgm'],
  results: [],
  diskIndexStatus: {
    entries: 184_210,
    dirs: 23_400,
    indexBytes: 42_600_000,
    contentDocs: 19_850,
    contentSegments: 64_120,
    contentBytes: 128_400_000,
    contentPending: 0,
    fullDiskAccess: true,
    appFullDiskAccess: true,
    statusError: null,
    checkingStatus: false,
    helperPath: '/Applications/Findex.app/Contents/Helpers/findex-index',
    indexDir: '~/Library/Application Support/Findex/DiskIndex',
  },
}

const mockListeners = new Set<(snap: SessionSnapshot) => void>()
const mockTrayListeners = new Set<(payload: TrayMenuState) => void>()
let mockTrayPaused = false

function buildMockTrayState(): TrayMenuState {
  const isZh =
    typeof window !== 'undefined' &&
    new URLSearchParams(window.location.search).get('lang') === 'zh-Hans'
  const line = mockTrayPaused
    ? isZh
      ? '已索引 2,348 个文件 · 已暂停'
      : '2,348 files indexed · paused'
    : isZh
      ? '已索引 2,348 个文件'
      : '2,348 files indexed'
  return {
    line,
    progress: null,
    searchable: 2348,
    files: 2348,
    pending: 0,
    unfinished: 0,
    paused: mockTrayPaused,
    busy: mockTrayPaused,
    activity: 'idle',
    hasFolders: true,
    hotkey: '⇧⌘Space',
    language: isZh ? 'zh-Hans' : 'en',
    theme: 'system',
    appearance: 'liquid-glass',
    updateMenu: null,
  }
}

function updateMock(patch: Partial<SessionSnapshot>): SessionSnapshot {
  mockSnapshot = {
    ...mockSnapshot,
    ...patch,
    generation: mockSnapshot.generation + 1,
    revision: mockSnapshot.revision + 1,
  }
  const q = mockSnapshot.query.trim().toLowerCase()
  const matchedByQuery = q
    ? MOCK_RESULTS.filter(
        (r) =>
          r.name.toLowerCase().includes(q) ||
          r.path.toLowerCase().includes(q) ||
          (r.semantic?.excerpt.toLowerCase().includes(q) ?? false) ||
          (r.file?.matches.some((m) => m.text.toLowerCase().includes(q)) ?? false),
      )
    : []
  const pool = q ? (matchedByQuery.length ? matchedByQuery : MOCK_RESULTS) : mockSnapshot.mode === 'recent' ? MOCK_RESULTS.slice(0, 2) : []
  const baseResults = pool.filter(
    (r) =>
      (!mockSnapshot.kindFilter || r.kind === mockSnapshot.kindFilter) &&
      (!mockSnapshot.sourceFilter || r.sources.includes(mockSnapshot.sourceFilter)),
  )
  mockSnapshot = {
    ...mockSnapshot,
    results: baseResults,
    selection: baseResults.some((r) => r.id === mockSnapshot.selection)
      ? mockSnapshot.selection
      : (baseResults[0]?.id ?? null),
  }
  queueMicrotask(() => {
    for (const cb of mockListeners) cb(mockSnapshot)
  })
  return mockSnapshot
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args)
}

export const sessionApi = {
  registerSurface(surface: SurfaceKind): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(mockSnapshot)
    return call('session_register_surface', { surface })
  },
  unregisterSurface(surface: SurfaceKind): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(mockSnapshot)
    return call('session_unregister_surface', { surface })
  },
  snapshot(): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(mockSnapshot)
    return call('session_snapshot')
  },
  setQuery(query: string): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ query, navigated: false }))
    return call('session_set_query', { query })
  },
  setMode(mode: SearchMode): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ mode }))
    return call('session_set_mode', { mode })
  },
  setFilters(filters: DiskIndexFilters): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ filters }))
    return call('session_set_filters', { filters })
  },
  setKindFilter(kind: ResultKind | null): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ kindFilter: kind }))
    return call('session_set_kind_filter', { kind })
  },
  setSourceFilter(source: MatchSource | null): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ sourceFilter: source }))
    return call('session_set_source_filter', { source })
  },
  select(id: string | null, navigated: boolean): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ selection: id, navigated }))
    return call('session_select', { id, navigated })
  },
  move(delta: number): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) {
      const idx = mockSnapshot.results.findIndex((r) => r.id === mockSnapshot.selection)
      const next = Math.max(0, Math.min(mockSnapshot.results.length - 1, idx + delta))
      return Promise.resolve(
        updateMock({ selection: mockSnapshot.results[next]?.id ?? null, navigated: true }),
      )
    }
    return call('session_move', { delta })
  },
  toggleWeaker(): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ showWeaker: !mockSnapshot.showWeaker }))
    return call('session_toggle_weaker')
  },
  loadMore(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('session_load_more')
  },
  refresh(): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({}))
    return call('session_refresh')
  },
  cancelComposition(): Promise<number> {
    if (!isTauriRuntime()) return Promise.resolve(mockSnapshot.generation + 1)
    return call('session_cancel_composition')
  },
  openResult(id: string, line: number | null): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('session_open_result', { id, line })
  },
  revealResult(id: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('session_reveal_result', { id })
  },
  async copyResult(id: string, pathOnly: boolean): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    const clipboardFallback = await call<string | null>('session_copy_result', { id, pathOnly })
    if (clipboardFallback && typeof navigator !== 'undefined' && navigator.clipboard) {
      await navigator.clipboard.writeText(clipboardFallback).catch(() => {})
    }
  },
  removeRecent(text: string): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) {
      return Promise.resolve(
        updateMock({ recentSearches: mockSnapshot.recentSearches.filter((x) => x !== text) }),
      )
    }
    return call('session_remove_recent', { text })
  },
  clearRecents(): Promise<SessionSnapshot> {
    if (!isTauriRuntime()) return Promise.resolve(updateMock({ recentSearches: [] }))
    return call('session_clear_recents')
  },
  refreshDiskIndexStatus(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('disk_index_status_refresh')
  },
  restartDiskIndex(): Promise<void> {
    if (!isTauriRuntime()) {
      updateMock({
        diskIndexStatus: {
          ...mockSnapshot.diskIndexStatus,
          fullDiskAccess: true,
          appFullDiskAccess: true,
          statusError: null,
        },
      })
      return Promise.resolve()
    }
    return call('disk_index_restart_daemon')
  },
  onSessionState(cb: (snapshot: SessionSnapshot) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      mockListeners.add(cb)
      return Promise.resolve(() => mockListeners.delete(cb))
    }
    return listen<SessionSnapshot>('session-state', (e) => cb(e.payload))
  },
}

export const appApi = {
  windowInfo(consumeSearch = false): Promise<WindowInfo> {
    if (!isTauriRuntime()) {
      return Promise.resolve({
        platform: 'macos',
        language: 'en',
        theme: 'system',
        appearance: 'liquid-glass',
        hotkey: '⇧⌘Space',
        hasCode: true,
      })
    }
    return call('window_info', { consumeSearch })
  },
  settingsInfo(): Promise<SettingsInfo> {
    if (!isTauriRuntime()) {
      const modelMode =
        typeof window !== 'undefined'
          ? new URLSearchParams(window.location.search).get('model') || 'ready'
          : 'ready'
      const mockModelsBytes =
        modelMode === 'ready'
          ? 865_075_456
          : modelMode === 'downloading'
            ? 363_000_000
            : 0
      const mockModelState =
        modelMode === 'downloading'
          ? { state: 'downloading', bytes: 363_000_000, total: 865_075_456 }
          : modelMode === 'waiting'
            ? { state: 'waiting' }
            : modelMode === 'failed'
              ? { state: 'failed', message: 'Network connection lost' }
              : modelMode === 'empty'
                ? { state: '' }
                : { state: 'ready', bytes: 865_075_456, total: 865_075_456 }
      return Promise.resolve({
        language: 'en',
        theme: 'system',
        appearance: 'liquid-glass',
        hotkey: '⇧⌘Space',
        shortcut: { method: 'grab' },
        canOpenAtLogin: true,
        openAtLogin: true,
        canChooseTrayClick: true,
        trayClick: 'panel',
        canCenter: true,
        centered: false,
        processorOnly: false,
        folders: ['/Users/demo/Documents', '/Users/demo/Desktop'],
        skipped: [],
        skipTypes: ['log', 'tmp'],
        indexHours: { on: false, start: 60, end: 420 },
        code: {
          folders: ['/Users/demo/Projects/Findex'],
          editors: [
            { id: 'vscode', name: 'Visual Studio Code', found: true },
            { id: 'cursor', name: 'Cursor', found: true },
            { id: 'zed', name: 'Zed', found: true },
          ],
          editor: 'vscode',
        },
        storage: {
          models: '~/Library/Application Support/Findex/Models',
          modelsBytes: mockModelsBytes,
          index: '~/Library/Application Support/Findex/index.noindex',
          indexBytes: 428_000_000,
          codeBytes: 64_200_000,
        },
        licenses: true,
        version: '0.2.0',
        state: {
          line: '18,420 of 18,420 files searchable',
          progress: null,
          searchable: 18_420,
          files: 18_420,
          pending: 0,
          unfinished: 0,
          paused: false,
          activity: 'idle',
          model: mockModelState,
        },
      })
    }
    return call('settings_info')
  },
  setupInfo(codeMode: boolean): Promise<SetupInfo> {
    if (!isTauriRuntime()) {
      return Promise.resolve({
        setUp: false,
        offered: ['/Users/demo/Desktop', '/Users/demo/Documents', '/Users/demo/Downloads'],
        chosen: [],
        skipped: [],
        codeOffered: ['/Users/demo/Projects'],
        hotkey: '⇧⌘Space',
        shortcut: { method: 'grab' },
        model: { state: 'ready' },
        state: { activity: 'idle', searchable: 0 },
      })
    }
    return call(codeMode ? 'code_setup_info' : 'setup_info')
  },
  estimate(folders: string[], code: boolean): Promise<EstimateAnswer[]> {
    if (!isTauriRuntime()) {
      return Promise.resolve(
        folders.map((folder) => ({
          folder,
          seconds: 4,
          later_seconds: 2,
          bytes: 12_000_000,
          files: { image: 120, doc: 45, pdf: 18 },
          subfolders: [],
          calibrated: true,
        })),
      )
    }
    return call('estimate', { folders, code })
  },
  summaries(code = false): Promise<{ roots: RootSummary[] }> {
    if (!isTauriRuntime()) {
      return Promise.resolve({
        roots: [
          {
            path: code ? '/Users/demo/Projects/Findex' : '/Users/demo/Documents',
            files: 1200,
            indexed: 1200,
            pending: 0,
            unfinished: 0,
            skipped: 0,
            failed: 0,
          },
        ],
      })
    }
    return call('ask', { request: { op: 'summaries', code } })
  },
  ask(request: Record<string, unknown>): Promise<unknown> {
    if (!isTauriRuntime()) return Promise.resolve({})
    return call('ask', { request })
  },
  readTextPreview(token: string): Promise<TextPreview> {
    if (!isTauriRuntime()) {
      return Promise.resolve({
        text: `// Preview snippet\npub fn compute_rrf_score(semantic_rank: Option<usize>, disk_index_rank: Option<usize>) -> f64 {\n    let mut score = 0.0;\n    if let Some(rank) = semantic_rank { score += 1.0 / (60.0 + (rank + 1) as f64); }\n    if let Some(rank) = disk_index_rank { score += 1.0 / (60.0 + (rank + 1) as f64); }\n    score\n}`,
        truncated: false,
        lineCount: 7,
      })
    }
    return call('read_text_preview', { token })
  },
  openWithApps(id: string): Promise<OpenWithApp[]> {
    if (!isTauriRuntime()) {
      const hit = MOCK_RESULTS.find((r) => r.id === id)
      const lower = (hit?.name ?? id).toLowerCase()
      if (/\.(png|jpe?g|gif|webp|bmp|svg)$/.test(lower)) {
        return Promise.resolve([
          { name: 'Preview', path: '/System/Applications/Preview.app', bundleId: 'com.apple.Preview', isDefault: true },
          { name: 'Google Chrome', path: '/Applications/Google Chrome.app', bundleId: 'com.google.Chrome', isDefault: false },
          { name: 'Safari', path: '/System/Applications/Safari.app', bundleId: 'com.apple.Safari', isDefault: false },
        ])
      }
      if (/\.(mp4|mov|mkv|webm|mp3|wav|m4a)$/.test(lower)) {
        return Promise.resolve([
          { name: 'QuickTime Player', path: '/System/Applications/QuickTime Player.app', bundleId: 'com.apple.QuickTimePlayerX', isDefault: true },
          { name: 'IINA', path: '/Applications/IINA.app', bundleId: 'com.colliderli.iina', isDefault: false },
        ])
      }
      if (/\.(pdf)$/.test(lower)) {
        return Promise.resolve([
          { name: 'Preview', path: '/System/Applications/Preview.app', bundleId: 'com.apple.Preview', isDefault: true },
          { name: 'Safari', path: '/System/Applications/Safari.app', bundleId: 'com.apple.Safari', isDefault: false },
        ])
      }
      return Promise.resolve([
        { name: 'Cursor', path: '/Applications/Cursor.app', bundleId: 'com.todesktop.230313mzl4w4u92', isDefault: true },
        { name: 'Sublime Text', path: '/Applications/Sublime Text.app', bundleId: 'com.sublimetext.4', isDefault: false },
        { name: 'TextEdit', path: '/System/Applications/TextEdit.app', bundleId: 'com.apple.TextEdit', isDefault: false },
        { name: 'Visual Studio Code', path: '/Applications/Visual Studio Code.app', bundleId: 'com.microsoft.VSCode', isDefault: false },
      ])
    }
    return call('open_with_apps', { id })
  },
  openWithApp(id: string, appPath: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('open_with_app', { id, appPath })
  },
  chooseOpenWithApp(id: string): Promise<boolean> {
    if (!isTauriRuntime()) return Promise.resolve(false)
    return call('choose_open_with_app', { id })
  },
  pickScopeFolder(): Promise<string | null> {
    if (!isTauriRuntime()) return Promise.resolve(null)
    return call('pick_scope_folder')
  },
  pickNearFile(): Promise<string | null> {
    if (!isTauriRuntime()) return Promise.resolve(null)
    return call('pick_near_file')
  },
  pickFolders(): Promise<string[]> {
    if (!isTauriRuntime()) return Promise.resolve([])
    return call('pick_folders')
  },
  applySetupFolders(folders: string[], skipped: string[]): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('apply_setup_folders', { folders, skipped })
  },
  setCodeFolders(folders: string[], skipped: string[]): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_code_folders', { folders, skipped })
  },
  finishSetup(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('finish_setup')
  },
  chooseFolders(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('choose_folders')
  },
  chooseCodeFolders(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('choose_code_folders')
  },
  removeFolder(folder: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('remove_folder', { folder })
  },
  removeCodeFolder(folder: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('remove_code_folder', { folder })
  },
  turnOffCode(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('turn_off_code')
  },
  setSkipped(skipped: string[]): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_skipped', { skipped })
  },
  setSkipTypes(types: string): Promise<string[]> {
    if (!isTauriRuntime()) return Promise.resolve(types.split(',').map((s) => s.trim()).filter(Boolean))
    return call('set_skip_types', { types })
  },
  setIndexHours(on: boolean, start: number, end: number): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_index_hours', { on, start, end })
  },
  setCodeEditor(editor: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_code_editor', { editor })
  },
  setOpenAtLogin(on: boolean): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_open_at_login', { on })
  },
  setCenterPanel(on: boolean): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_center_panel', { on })
  },
  setProcessorOnly(on: boolean): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_processor_only', { on })
  },
  setTrayClick(click: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_tray_click', { click })
  },
  setHotkey(hotkey: string): Promise<string> {
    if (!isTauriRuntime()) return Promise.resolve(hotkey)
    return call('set_hotkey', { hotkey })
  },
  holdHotkey(held: boolean): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('hold_hotkey', { held })
  },
  setHotkeyTestMode(active: boolean): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_hotkey_test_mode', { active })
  },
  pauseIndexing(paused: boolean): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('pause_indexing', { paused })
  },
  indexNow(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('index_now')
  },
  downloadModel(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('download_model')
  },
  setModelSource(source: string, customUrl?: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_model_source', { source, customUrl: customUrl ?? null })
  },
  modelDownloadLinks(): Promise<{
    preferred: string
    hfMirror: string
    huggingface: string
    files: string[]
  }> {
    if (!isTauriRuntime()) {
      const hfMirror = [
        'https://hf-mirror.com/ggml-org/embeddinggemma-2-GGUF/resolve/bfcd298762cc34d0357ece5ebdd31791a3a374d8/embeddinggemma-2-Q8_0.gguf',
        'https://hf-mirror.com/ggml-org/embeddinggemma-2-GGUF/resolve/bfcd298762cc34d0357ece5ebdd31791a3a374d8/mmproj-embeddinggemma-2-Q8_0.gguf',
      ].join('\n')
      const huggingface = hfMirror.replaceAll('https://hf-mirror.com', 'https://huggingface.co')
      return Promise.resolve({
        preferred: hfMirror,
        hfMirror,
        huggingface,
        files: ['embeddinggemma-2-Q8_0.gguf', 'mmproj-embeddinggemma-2-Q8_0.gguf'],
      })
    }
    return call('model_download_links')
  },
  importModelFiles(): Promise<{
    cancelled?: boolean
    imported?: string[]
    missing?: string[]
    ready?: boolean
    folder?: string
  }> {
    if (!isTauriRuntime()) return Promise.resolve({ cancelled: true })
    return call('import_model_files')
  },
  setLanguage(language: Language): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_language', { language })
  },
  setTheme(theme: ThemeMode): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_theme', { theme })
  },
  setAppearance(appearance: AppearanceStyle): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('set_appearance', { appearance })
  },
  openWindow(query?: string, kind?: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('open_window', { query: query ?? null, kind: kind ?? null })
  },
  openSettings(tab?: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('open_settings', { tab: tab ?? null })
  },
  closeWindow(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('close_window')
  },
  hidePanel(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('hide_panel')
  },
  setPanelHeight(height: number): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('panel_height', { height })
  },
  setPanelArea(x: number, y: number, width: number, height: number): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('panel_area', { x, y, width, height })
  },
  resetPanelPosition(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('reset_panel_position')
  },
  trayMenuState(): Promise<TrayMenuState> {
    if (!isTauriRuntime()) return Promise.resolve(buildMockTrayState())
    return call('tray_menu_state')
  },
  trayAction(
    action: 'search' | 'open' | 'folders' | 'index' | 'pause' | 'license' | 'settings' | 'update' | 'quit',
  ): Promise<void> {
    if (!isTauriRuntime()) {
      if (action === 'pause') {
        mockTrayPaused = !mockTrayPaused
        const next = buildMockTrayState()
        for (const fn of mockTrayListeners) fn(next)
      }
      return Promise.resolve()
    }
    return call('tray_action', { action })
  },
  hideTrayMenu(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('hide_tray_menu')
  },
  setTrayMenuHeight(height: number): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('tray_menu_height', { height })
  },
  debugQuery(): Promise<string | null> {
    if (!isTauriRuntime()) return Promise.resolve(null)
    return call('debug_query')
  },
  revealPath(path: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('reveal', { path })
  },
  copyText(text: string): Promise<void> {
    if (!isTauriRuntime()) {
      if (typeof navigator !== 'undefined' && navigator.clipboard) {
        return navigator.clipboard.writeText(text).catch(() => {})
      }
      return Promise.resolve()
    }
    return call('copy_text', { text })
  },
  openPrivacySettings(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('open_privacy_settings')
  },
  showDiskIndexHelper(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('show_disk_index_helper')
  },
  showDiskIndexFolder(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('show_disk_index_folder')
  },
  openLicenses(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('open_licenses')
  },
  checkWebsiteUpdate(): Promise<WebsiteUpdateStatus> {
    if (!isTauriRuntime()) {
      const win = isWindowsHost()
      return Promise.resolve({
        currentVersion: '0.8.0',
        latestVersion: '0.8.0',
        updateAvailable: false,
        downloadUrl: win ? 'https://findexmac.com/download/win-x64' : 'https://findexmac.com/download/mac',
        downloadFilename: win ? 'Findex_0.8.0_x64-setup.exe' : 'Findex-0.7.0-arm64.dmg',
        checked: true,
        error: null,
      })
    }
    return call('check_website_update')
  },
  openUpdateDownload(url?: string): Promise<void> {
    if (!isTauriRuntime()) {
      if (typeof window !== 'undefined') {
        const fallback = isWindowsHost()
          ? 'https://findexmac.com/download/win-x64'
          : 'https://findexmac.com/download/mac'
        window.open(url || fallback, '_blank')
      }
      return Promise.resolve()
    }
    return call('open_update_download', { url: url ?? null })
  },
  dragOut(path: string): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('drag_out', { path })
  },
  classifyDroppedPaths(paths: string[]): Promise<DroppedPathInfo[]> {
    if (!isTauriRuntime()) return Promise.resolve([])
    return call('classify_dropped_paths', { paths })
  },
  onFileDrop(
    cb: (event: { type: 'enter' | 'over' | 'drop' | 'leave'; paths?: string[] }) => void,
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return getCurrentWebview().onDragDropEvent((e) => {
      const payload = e.payload
      if (payload.type === 'enter' || payload.type === 'drop') {
        cb({ type: payload.type, paths: payload.paths })
      } else {
        cb({ type: payload.type })
      }
    })
  },
  debugReport(report: Record<string, unknown>): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('debug_report', { report })
  },
  async startDragging(): Promise<void> {
    if (!isTauriRuntime()) return
    try {
      await getCurrentWindow().startDragging()
    } catch {
      // Ignore if window dragging isn't allowed on this platform.
    }
  },
  onSettingsChanged(cb: (payload: SettingsChangedEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen<SettingsChangedEvent>('settings-changed', (e) => cb(e.payload))
  },
  onState(cb: (payload: Record<string, unknown>) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      const handler = (payload: TrayMenuState) => cb(payload as Record<string, unknown>)
      mockTrayListeners.add(handler)
      return Promise.resolve(() => {
        mockTrayListeners.delete(handler)
      })
    }
    return listen<Record<string, unknown>>('state', (e) => cb(e.payload))
  },
  onTrayShown(cb: (payload: TrayMenuState) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen<TrayMenuState>('tray-shown', (e) => cb(e.payload))
  },
  onModel(cb: (payload: Record<string, unknown>) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen<Record<string, unknown>>('model', (e) => cb(e.payload))
  },
  onPanelShown(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen('panel-shown', () => cb())
  },
  onWindowSearch(cb: (payload: { query: string; kind?: string | null }) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen<{ query: string; kind?: string | null }>('window-search', (e) => cb(e.payload))
  },
  onWindowOverlay(cb: (overlay: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen<string>('window-overlay', (e) => cb(e.payload))
  },
  onDebugQuery(cb: (query: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen<string>('debug-query', (e) => cb(e.payload))
  },
  onHotkeyTested(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => {})
    return listen('hotkey-tested', () => cb())
  },
}

const mockLicenseListeners = new Set<(status: LicenseStatus) => void>()
const nowMockSec = Math.floor(Date.now() / 1000)
let mockLicenseState: LicenseStatus = {
  state: 'trial',
  unlocked: true,
  environment: 'test',
  key: null,
  keyMasked: null,
  productName: null,
  customerEmail: null,
  trialDaysTotal: 3,
  trialEndsAt: nowMockSec + 3 * 86400,
  trialRemainingSecs: 3 * 86400,
  trialDaysRemaining: 3,
  offlineGrace: false,
  activationsUsed: 0,
  activationsLimit: 1,
  devices: [],
  currentDeviceName: 'MacBook-Pro (a1b2c3d4)',
  lastValidatedAt: null,
  lastError: null,
  purchaseUrl: 'https://findexmac.com/#pricing',
  canManageRemoteDevices: false,
}

function notifyMockLicense() {
  for (const cb of mockLicenseListeners) cb({ ...mockLicenseState })
}

export const licenseApi = {
  status(): Promise<LicenseStatus> {
    if (!isTauriRuntime()) return Promise.resolve({ ...mockLicenseState })
    return call('license_status')
  },
  activate(key: string): Promise<LicenseStatus> {
    if (!isTauriRuntime()) {
      const trimmed = key.trim()
      if (!trimmed) return Promise.reject('INVALID_LICENSE_KEY')
      mockLicenseState = {
        ...mockLicenseState,
        state: 'active',
        unlocked: true,
        key: trimmed,
        keyMasked: `${trimmed.slice(0, 4)}-••••-${trimmed.slice(-4)}`,
        productName: 'Findex Single Mac',
        activationsUsed: 1,
        activationsLimit: 1,
        offlineGrace: false,
        lastValidatedAt: Math.floor(Date.now() / 1000),
        lastError: null,
        devices: [
          {
            instanceId: 'mock-lki-1',
            name: mockLicenseState.currentDeviceName,
            activatedAt: new Date().toISOString(),
            isCurrent: true,
          },
        ],
      }
      notifyMockLicense()
      return Promise.resolve({ ...mockLicenseState })
    }
    return call('license_activate', { key })
  },
  validate(): Promise<LicenseStatus> {
    if (!isTauriRuntime()) return Promise.resolve({ ...mockLicenseState })
    return call('license_validate')
  },
  deactivate(instanceId?: string): Promise<LicenseStatus> {
    if (!isTauriRuntime()) {
      mockLicenseState = {
        ...mockLicenseState,
        state: mockLicenseState.trialRemainingSecs > 0 ? 'trial' : 'expired',
        unlocked: mockLicenseState.trialRemainingSecs > 0,
        key: null,
        keyMasked: null,
        productName: null,
        activationsUsed: 0,
        devices: [],
        lastError: null,
      }
      notifyMockLicense()
      return Promise.resolve({ ...mockLicenseState })
    }
    return call('license_deactivate', { instanceId: instanceId ?? null })
  },
  deactivateAll(): Promise<LicenseStatus> {
    if (!isTauriRuntime()) return licenseApi.deactivate()
    return call('license_deactivate_all')
  },
  openLicense(): Promise<void> {
    if (!isTauriRuntime()) return Promise.resolve()
    return call('open_license')
  },
  openPurchasePage(): Promise<void> {
    if (!isTauriRuntime()) {
      if (typeof window !== 'undefined') {
        window.open(
          isWindowsHost() ? 'https://findexmac.com/win#pricing' : 'https://findexmac.com/#pricing',
          '_blank',
        )
      }
      return Promise.resolve()
    }
    return call('open_purchase_page')
  },
  onLicenseChanged(cb: (status: LicenseStatus) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      mockLicenseListeners.add(cb)
      return Promise.resolve(() => {
        mockLicenseListeners.delete(cb)
      })
    }
    return listen<LicenseStatus>('license-changed', (e) => cb(e.payload))
  },
}
