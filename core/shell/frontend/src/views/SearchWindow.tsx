import { createInputController } from '@ui-sdk/react/input'
import {
  Camera,
  ChevronDown,
  ChevronUp,
  Clock,
  Code2,
  File,
  FileText,
  Film,
  Folder,
  FolderPlus,
  Image as ImageIcon,
  KeyRound,
  LayoutGrid,
  List,
  Music,
  PanelRight,
  RotateCw,
  Search,
  Settings,
  ShieldAlert,
  Sparkles,
  X,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { FolderPickerDialog } from '@/components/FolderPickerDialog'
import { IndexStatusPopover } from '@/components/IndexStatusPopover'
import { LicenseDialog } from '@/components/LicenseDialog'
import { PreviewDetail } from '@/components/PreviewDetail'
import { QuerySyntaxDialog } from '@/components/QuerySyntaxDialog'
import { QuickPreviewDialog } from '@/components/QuickPreviewDialog'
import { ResultContextMenu, type ContextMenuState } from '@/components/ResultContextMenu'
import { ResultGridCard } from '@/components/ResultGridCard'
import { ResultRow } from '@/components/ResultRow'
import { SearchOptionsPopover } from '@/components/SearchOptionsPopover'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import {
  GlassButtonGroup,
  GlassButtonGroupItem,
  GlassButtonGroupSeparator,
} from '@/components/liquid-glass/glass-button-group'
import { GlassInput } from '@/components/liquid-glass/glass-input'
import { LiquidGlassTabs, type GlassTabOption } from '@/components/LiquidGlassTabs'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import { buildActiveFilterChips, type ActiveFilterChip } from '@/lib/activeFilters'
import { basenameOf, formatCount, formatTrialRemaining } from '@/lib/format'
import { isInsidePath, samePath } from '@/lib/folderSelection'
import { isEnterBlockedByIme, isEscapeBlockedByIme, isImeEvent } from '@/lib/ime'
import { shouldSpaceTriggerPreview } from '@/lib/keyboard'
import { canDragWindowHeaderFromTarget } from '@/lib/panelDrag'
import { appApi, isMacHost, licenseApi } from '@/lib/tauri'
import {
  glassButtonGroupPropsFor,
  glassButtonPropsFor,
  glassPopoverSurfaceClassFor,
  glassTabsClassFor,
  searchInputPropsFor,
  type ResolvedTheme,
} from '@/lib/theme'
import {
  DEFAULT_FILTERS,
  type AppearanceStyle,
  type AppRuntimeState,
  type CombinedResultDto,
  type Language,
  type LicenseStatus,
  type MatchSource,
  type ModelStateInfo,
  type ResultKind,
  type SearchMode,
  type ThemeMode,
} from '@/lib/types'
import { useSession } from '@/lib/useSession'
import { SettingsView, type SettingsTab } from '@/views/SettingsView'

interface SearchWindowProps {
  resolvedTheme: ResolvedTheme
  language?: Language
  themeMode?: ThemeMode
  appearance?: AppearanceStyle
  onLanguageChange?: (lang: Language) => void
  onThemeChange?: (theme: ThemeMode) => void
  onAppearanceChange?: (appearance: AppearanceStyle) => void
}

type KindTabValue = 'all' | ResultKind

const SHORTCUT_KINDS: Record<string, ResultKind | null> = {
  '1': null,
  '2': 'screenshots',
  '3': 'images',
  '4': 'documents',
  '5': 'video',
  '6': 'audio',
  '7': 'code',
}

function placeholderKeyFor(mode: SearchMode): string {
  switch (mode) {
    case 'meaning':
      return 'Describe it: “payment error screenshot”, “zebra in a video”…'
    case 'names':
      return 'Find a file or folder by name…'
    case 'content':
      return 'Find exact text inside files…'
    case 'regex':
      return 'Search inside files with a regular expression…'
    case 'symbols':
      return 'Find a symbol definition…'
    case 'recent':
      return 'Filter recently opened files by name…'
    default:
      return 'Search a name, words in a file, or describe what you remember…'
  }
}

export function SearchWindow({
  resolvedTheme,
  language = 'en',
  themeMode = 'system',
  appearance = 'liquid-glass',
  onLanguageChange = () => {},
  onThemeChange = () => {},
  onAppearanceChange = () => {},
}: SearchWindowProps) {
  const { lang, t } = useI18n()
  const inputLook = searchInputPropsFor(appearance, resolvedTheme)
  const btnLook = glassButtonPropsFor(appearance, resolvedTheme)
  const btnGroupLook = glassButtonGroupPropsFor(appearance, resolvedTheme)
  const tabsLook = glassTabsClassFor(appearance)
  const {
    snapshot,
    inputValue,
    composing,
    onCompositionStart,
    onCompositionUpdate,
    onInputValueChange,
    onCompositionEnd,
    commitQuery,
    setMode,
    setFilters,
    setKindFilter,
    setSourceFilter,
    selectResult,
    moveSelection,
    toggleWeaker,
    loadMore,
    refresh,
    openResult,
    revealResult,
    copyResult,
    removeRecent,
    clearRecents,
    refreshDiskIndexStatus,
    restartDiskIndex,
  } = useSession('window')

  const [inputCtrl] = useState(createInputController)
  const [showPreview, setShowPreview] = useState(true)
  const [quickPreviewOpen, setQuickPreviewOpen] = useState(false)
  const [syntaxOpen, setSyntaxOpen] = useState(false)
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null)
  const [dragHovering, setDragHovering] = useState(false)
  const [layoutPref, setLayoutPref] = useState<'auto' | 'list' | 'grid'>(() => {
    try {
      const saved = localStorage.getItem('findex:resultLayout')
      return saved === 'list' || saved === 'grid' ? saved : 'auto'
    } catch {
      return 'auto'
    }
  })
  const [settingsOpen, setSettingsOpen] = useState(false)
  const [settingsTab, setSettingsTab] = useState<SettingsTab>('general')
  const [settingsRefreshToken, setSettingsRefreshToken] = useState(0)
  const [folderPickerOpen, setFolderPickerOpen] = useState(false)
  const [licenseOpen, setLicenseOpen] = useState(false)
  const [licenseStatus, setLicenseStatus] = useState<LicenseStatus | null>(null)
  const [appState, setAppState] = useState<AppRuntimeState>({})
  const [configuredFolders, setConfiguredFolders] = useState<string[]>([])
  const [fdaBannerDismissed, setFdaBannerDismissed] = useState(false)
  const [debugRequest, setDebugRequest] = useState<{
    query: string
    settings?: boolean
    copy?: boolean
  } | null>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const initCalledRef = useRef(false)
  const debugSentRef = useRef(false)
  const mac = isMacHost()

  const applyOverlayCommand = useCallback((overlay: string) => {
    if (overlay === 'folders') {
      setFolderPickerOpen(true)
      return
    }
    if (overlay === 'license') {
      setSettingsOpen(false)
      setLicenseOpen(true)
      return
    }
    if (overlay === 'settings' || overlay.startsWith('settings:')) {
      const requestedTab = overlay.split(':')[1]
      if (
        requestedTab === 'folders' ||
        requestedTab === 'storage' ||
        requestedTab === 'general'
      ) {
        setSettingsTab(requestedTab)
      } else {
        setSettingsTab('general')
      }
      setSettingsOpen(true)
    }
  }, [])

  const selectedResult: CombinedResultDto | null = useMemo(() => {
    if (!snapshot.results.length) return null
    return (
      snapshot.results.find((r) => r.id === snapshot.selection) ??
      snapshot.results[0] ??
      null
    )
  }, [snapshot.results, snapshot.selection])

  const selectedIndex = useMemo(() => {
    if (!selectedResult) return -1
    return snapshot.results.findIndex((r) => r.id === selectedResult.id)
  }, [snapshot.results, selectedResult])

  // Initial handoff from panel or --debug-window, plus warm window-search events
  useEffect(() => {
    if (!initCalledRef.current) {
      initCalledRef.current = true
      appApi
        .windowInfo(true)
        .then((info) => {
          if (info.state) setAppState(info.state)
          if (Array.isArray(info.folders)) setConfiguredFolders(info.folders)
          if (info.search?.query) {
            commitQuery(info.search.query).catch(() => {})
            if (info.search.kind) {
              setKindFilter(info.search.kind as ResultKind).catch(() => {})
            }
          }
            if (info.overlay) {
              applyOverlayCommand(info.overlay)
            }
            if (info.debugQuery != null) {
              setDebugRequest({
                query: info.debugQuery,
                settings: info.debugSettings,
                copy: info.debugCopy,
              })
              if (info.debugQuery) {
                commitQuery(info.debugQuery).catch(() => {})
              }
            }
          })
          .catch(() => {})
    }

    let unlisten: (() => void) | null = null
    let unlistenOverlay: (() => void) | null = null
    let unlistenState: (() => void) | null = null
    let unlistenModel: (() => void) | null = null
    let unlistenSettings: (() => void) | null = null
    appApi
      .onWindowSearch((payload) => {
        if (payload?.query != null) {
          commitQuery(payload.query).catch(() => {})
        }
        if (payload?.kind !== undefined) {
          setKindFilter((payload.kind as ResultKind | null) ?? null).catch(() => {})
        }
      })
      .then((fn) => {
        unlisten = fn
      })
    appApi
      .onWindowOverlay((overlay) => applyOverlayCommand(overlay))
      .then((fn) => {
        unlistenOverlay = fn
      })
    appApi
      .onState((payload) => setAppState(payload as AppRuntimeState))
      .then((fn) => {
        unlistenState = fn
      })
    appApi
      .onModel((payload) => {
        const model = payload as unknown as ModelStateInfo
        setAppState((prev) => ({ ...prev, model }))
      })
      .then((fn) => {
        unlistenModel = fn
      })
    appApi
      .onSettingsChanged((payload) => {
        if (Array.isArray(payload.folders)) setConfiguredFolders(payload.folders)
      })
      .then((fn) => {
        unlistenSettings = fn
      })
    return () => {
      if (unlisten) unlisten()
      if (unlistenOverlay) unlistenOverlay()
      if (unlistenState) unlistenState()
      if (unlistenModel) unlistenModel()
      if (unlistenSettings) unlistenSettings()
    }
  }, [applyOverlayCommand, commitQuery, setKindFilter])

  // Emit debug_report once debugRequest settles (works for both "" and non-empty queries)
  const debugTimerRef = useRef<number | null>(null)
  useEffect(() => {
    if (!debugRequest || debugSentRef.current) return
    if (snapshot.searching) return
    if (debugRequest.query && snapshot.query !== debugRequest.query) return
    if (debugTimerRef.current) window.clearTimeout(debugTimerRef.current)
    debugTimerRef.current = window.setTimeout(async () => {
      if (debugSentRef.current) return
      debugSentRef.current = true
      if (debugRequest.settings) {
        await appApi.openSettings().catch(() => {})
        return
      }
      if (debugRequest.copy && selectedResult) {
        await copyResult(selectedResult.id, false).catch(() => {})
      }
      const groups: Record<string, number> = {}
      for (const r of snapshot.results) {
        groups[r.kind] = (groups[r.kind] ?? 0) + 1
      }
      const thumbs = document.querySelectorAll('[data-thumbnail-loaded="true"]').length
      appApi
        .debugReport({
          selected: snapshot.selection,
          results: snapshot.results.length,
          groups,
          preview: selectedResult
            ? { id: selectedResult.id, tag: selectedResult.kind }
            : null,
          thumbnails: thumbs,
          status: snapshot.diskIndexStatus,
        })
        .catch(() => {})
    }, 150)
    return () => {
      if (debugTimerRef.current) window.clearTimeout(debugTimerRef.current)
    }
  }, [copyResult, debugRequest, snapshot, selectedResult])

  // Keep keyboard-selected row visible in the scroll list
  useEffect(() => {
    if (!snapshot.selection || !listRef.current) return
    const target = listRef.current.querySelector<HTMLElement>(
      `[data-result-id="${CSS.escape(snapshot.selection)}"]`,
    )
    target?.scrollIntoView({ block: 'nearest' })
  }, [snapshot.selection])

  // Subscribe to license status changes
  useEffect(() => {
    let active = true
    let unlisten: (() => void) | null = null
    licenseApi
      .status()
      .then((res) => {
        if (active) setLicenseStatus(res)
      })
      .catch(() => {})
    licenseApi
      .onLicenseChanged((next) => {
        if (active) setLicenseStatus(next)
      })
      .then((fn) => {
        if (active) unlisten = fn
        else fn()
      })
    return () => {
      active = false
      if (unlisten) unlisten()
    }
  }, [])

  // Focus input on initial mount and window focus (unless an overlay is open)
  useEffect(() => {
    if (settingsOpen || folderPickerOpen || licenseOpen || licenseStatus?.state === 'expired') return
    const id = window.setTimeout(() => inputCtrl.focus(), 40)
    const onFocus = () => inputCtrl.focus()
    window.addEventListener('focus', onFocus)
    return () => {
      window.clearTimeout(id)
      window.removeEventListener('focus', onFocus)
    }
  }, [folderPickerOpen, inputCtrl, licenseOpen, licenseStatus?.state, settingsOpen])

  const handleOpen = useCallback(
    (id: string, line: number | null = null) => {
      openResult(id, line).catch((err) => toast.error(String(err)))
    },
    [openResult],
  )

  const handleReveal = useCallback(
    (id: string) => {
      revealResult(id).catch((err) => toast.error(String(err)))
    },
    [revealResult],
  )

  const handleCopyFile = useCallback(
    (id: string) => {
      copyResult(id, false)
        .then(() => toast.success(t('File copied')))
        .catch((err) => toast.error(String(err)))
    },
    [copyResult, t],
  )

  const handleCopyPath = useCallback(
    (id: string) => {
      copyResult(id, true)
        .then(() => toast.success(t('Path copied')))
        .catch((err) => toast.error(String(err)))
    },
    [copyResult, t],
  )

  const handleUseScope = useCallback(
    (folder: string) => {
      setFilters({ ...snapshot.filters, scope: folder }).catch(() => {})
    },
    [setFilters, snapshot.filters],
  )

  const handleRowContextMenu = useCallback(
    (event: React.MouseEvent, result: CombinedResultDto) => {
      event.preventDefault()
      selectResult(result.id, true).catch(() => {})
      setContextMenu({ result, x: event.clientX, y: event.clientY })
    },
    [selectResult],
  )

  const useGrid =
    layoutPref === 'grid' ||
    (layoutPref === 'auto' &&
      (snapshot.kindFilter === 'screenshots' ||
        snapshot.kindFilter === 'images' ||
        snapshot.kindFilter === 'video'))

  const toggleLayout = useCallback(() => {
    const next = useGrid ? 'list' : 'grid'
    setLayoutPref(next)
    try {
      localStorage.setItem('findex:resultLayout', next)
    } catch {
      // Ignore storage errors in restricted webviews.
    }
  }, [useGrid])

  // Bidirectional drag-and-drop: drop folders to scope search or add index roots
  const dropContextRef = useRef({
    settingsOpen,
    settingsTab,
    filters: snapshot.filters,
    t,
  })
  dropContextRef.current = {
    settingsOpen,
    settingsTab,
    filters: snapshot.filters,
    t,
  }
  useEffect(() => {
    let unlistenDrop: (() => void) | null = null
    appApi
      .onFileDrop(async (event) => {
        if (event.type === 'enter' || event.type === 'over') {
          setDragHovering(true)
          return
        }
        if (event.type === 'leave') {
          setDragHovering(false)
          return
        }
        setDragHovering(false)
        const paths = event.paths ?? []
        if (!paths.length) return
        try {
          const classified = await appApi.classifyDroppedPaths(paths)
          if (!classified.length) return
          const ctx = dropContextRef.current
          if (ctx.settingsOpen && ctx.settingsTab === 'folders') {
            const dirs = classified.filter((p) => p.isDir).map((p) => p.path)
            if (!dirs.length) return
            const sInfo = await appApi.settingsInfo()
            const merged = [...sInfo.folders]
            for (const d of dirs) {
              if (!merged.some((existing) => samePath(existing, d))) merged.push(d)
            }
            await appApi.applySetupFolders(merged, sInfo.skipped)
            setSettingsRefreshToken((n) => n + 1)
            toast.success(ctx.t('Added %lld folder(s) to search', dirs.length))
          } else {
            const firstDir =
              classified.find((p) => p.isDir)?.path ?? classified[0]?.parentDir
            if (firstDir) {
              await setFilters({ ...ctx.filters, scope: firstDir })
              toast.success(ctx.t('Searching inside %@', basenameOf(firstDir)))
            }
          }
        } catch (err) {
          toast.error(String(err))
        }
      })
      .then((fn) => {
        unlistenDrop = fn
      })
    return () => {
      if (unlistenDrop) unlistenDrop()
    }
  }, [setFilters])

  // Keyboard shortcuts
  useEffect(() => {
    if (settingsOpen || folderPickerOpen || licenseOpen || licenseStatus?.state === 'expired') return
    const onKeyDown = (event: KeyboardEvent) => {
      const mod = event.metaKey || event.ctrlKey
      const activeEl = document.activeElement as HTMLElement | null
      const activeTag = activeEl?.tagName
      const inTextInput =
        activeTag === 'INPUT' ||
        activeTag === 'TEXTAREA' ||
        Boolean(activeEl?.isContentEditable)
      const inSearchInput = Boolean(activeEl?.hasAttribute('data-search-input'))

      if (mod && (event.key.toLowerCase() === 'f' || event.key.toLowerCase() === 'l')) {
        event.preventDefault()
        inputCtrl.focus()
        const inputEl = document.querySelector<HTMLInputElement>('[data-search-input]')
        inputEl?.select()
        return
      }

      if (mod && event.key.toLowerCase() === 'r') {
        event.preventDefault()
        refresh().catch(() => {})
        return
      }

      if (mod && event.key === ',') {
        event.preventDefault()
        setSettingsTab('general')
        setSettingsOpen(true)
        return
      }

      if (mod && event.key.toLowerCase() === 'w') {
        event.preventDefault()
        appApi.closeWindow().catch(() => {})
        return
      }

      if (mod && event.key in SHORTCUT_KINDS) {
        event.preventDefault()
        setKindFilter(SHORTCUT_KINDS[event.key] ?? null).catch(() => {})
        return
      }

      if (mod && event.key.toLowerCase() === 'y') {
        if (selectedResult) {
          event.preventDefault()
          setQuickPreviewOpen((prev) => !prev)
        }
        return
      }

      if (
        shouldSpaceTriggerPreview({
          key: event.key,
          metaKey: event.metaKey,
          ctrlKey: event.ctrlKey,
          altKey: event.altKey,
          composing,
          isIme: isImeEvent(event),
          hasSelection: Boolean(selectedResult),
          inTextInput,
          inSearchInput,
          navigated: snapshot.navigated,
          quickPreviewOpen,
        })
      ) {
        event.preventDefault()
        setQuickPreviewOpen((prev) => !prev)
        return
      }

      if (isEscapeBlockedByIme(event, composing)) {
        return
      }
      if (event.key === 'Escape') {
        if (event.defaultPrevented || document.querySelector('[data-glass-popup], [data-findex-popover]')) {
          return
        }
        if (quickPreviewOpen) {
          event.preventDefault()
          setQuickPreviewOpen(false)
        } else if (syntaxOpen) {
          event.preventDefault()
          setSyntaxOpen(false)
        } else if (inputValue || snapshot.query) {
          event.preventDefault()
          commitQuery('').catch(() => {})
        }
        return
      }

      if (mod && event.key.toLowerCase() === 'c' && snapshot.navigated && selectedResult) {
        const textSel = window.getSelection()?.toString()
        if (!textSel) {
          event.preventDefault()
          if (event.altKey) {
            handleCopyPath(selectedResult.id)
          } else {
            handleCopyFile(selectedResult.id)
          }
        }
        return
      }

      if (quickPreviewOpen) return

      if (composing || isImeEvent(event)) return

      if (event.key === 'ArrowDown' && snapshot.results.length > 0) {
        event.preventDefault()
        moveSelection(1).catch(() => {})
        return
      }

      if (event.key === 'ArrowUp' && snapshot.results.length > 0) {
        event.preventDefault()
        moveSelection(-1).catch(() => {})
        return
      }

      if (isEnterBlockedByIme(event, composing)) {
        return
      }

      if (event.key === 'Enter' && selectedResult) {
        const activeEl = document.activeElement as HTMLElement | null
        const inControl =
          activeEl &&
          activeEl.tagName !== 'BODY' &&
          !activeEl.hasAttribute('data-search-input') &&
          Boolean(activeEl.closest('button, a, select, [role="menuitem"], [data-glass-popup], [data-findex-popover]'))
        if (inControl) return
        event.preventDefault()
        if (mod) {
          handleReveal(selectedResult.id)
        } else {
          handleOpen(selectedResult.id, selectedResult.file?.matches[0]?.line ?? null)
        }
      }
    }

    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [
    composing,
    commitQuery,
    folderPickerOpen,
    handleCopyFile,
    handleCopyPath,
    handleOpen,
    handleReveal,
    inputCtrl,
    inputValue,
    licenseOpen,
    licenseStatus?.state,
    moveSelection,
    quickPreviewOpen,
    refresh,
    selectedResult,
    setKindFilter,
    settingsOpen,
    snapshot.navigated,
    snapshot.query,
    snapshot.results.length,
    syntaxOpen,
  ])

  const kindTabs: GlassTabOption<KindTabValue>[] = useMemo(
    () => [
      { value: 'all', label: t('All'), icon: <LayoutGrid /> },
      { value: 'screenshots', label: t('Screenshots'), icon: <Camera /> },
      { value: 'images', label: t('Images'), icon: <ImageIcon /> },
      { value: 'documents', label: t('Documents'), icon: <FileText /> },
      { value: 'video', label: t('Video'), icon: <Film /> },
      { value: 'audio', label: t('Audio'), icon: <Music /> },
      { value: 'code', label: t('Code'), icon: <Code2 /> },
      { value: 'folders', label: t('Folders'), icon: <Folder /> },
      { value: 'other', label: t('Other'), icon: <File /> },
    ],
    [t],
  )

  const activeKindTab: KindTabValue = snapshot.kindFilter ?? 'all'
  const hasActiveFilters = Boolean(
    snapshot.filters.scope ||
      snapshot.filters.ext ||
      snapshot.filters.type ||
      snapshot.filters.kind ||
      snapshot.filters.size ||
      snapshot.filters.mtime ||
      snapshot.filters.git ||
      snapshot.filters.near,
  )
  const showHome =
    !snapshot.query.trim() &&
    snapshot.mode !== 'recent' &&
    !hasActiveFilters &&
    snapshot.results.length === 0

  const statusText = useMemo(() => {
    if (showHome) {
      return t('Names, text and meaning — one search')
    }
    if (snapshot.searching && !snapshot.results.length) {
      return t('Searching…')
    }
    const countLabel =
      snapshot.results.length === 1
        ? t('1 result')
        : t('%@ results', formatCount(snapshot.results.length, lang))
    const parts = [countLabel]
    if (snapshot.searching) parts.push(t(' · searching…'))
    else if (snapshot.partial) parts.push(t(' · partial results'))
    if (snapshot.contentPending > 0) {
      parts.push(t(' · %@ pending', formatCount(snapshot.contentPending, lang)))
    }
    if (snapshot.tookUs != null && !snapshot.searching) {
      parts.push(` · ${t('%.2f ms', snapshot.tookUs / 1000)}`)
    }
    return parts.join('')
  }, [lang, showHome, snapshot, t])

  const activeFilterChips = useMemo(
    () => buildActiveFilterChips(snapshot.mode, snapshot.filters, snapshot.sourceFilter, lang, t),
    [lang, snapshot.filters, snapshot.mode, snapshot.sourceFilter, t],
  )

  const handleClearFilterChip = useCallback(
    (chip: ActiveFilterChip) => {
      if (chip.clear.kind === 'mode') {
        setMode('automatic').catch(() => {})
      } else if (chip.clear.kind === 'source') {
        setSourceFilter(null).catch(() => {})
      } else {
        setFilters({ ...snapshot.filters, ...chip.clear.patch }).catch(() => {})
      }
    },
    [setFilters, setMode, setSourceFilter, snapshot.filters],
  )

  const scopeOutsideSemantic = useMemo(() => {
    const scope = snapshot.filters.scope
    if (!scope || !configuredFolders.length) return false
    return !configuredFolders.some((f) => samePath(scope, f) || isInsidePath(scope, f))
  }, [configuredFolders, snapshot.filters.scope])

  const modelState = appState.model
  const modelDownloadingPct =
    modelState?.state === 'downloading' && (modelState.total ?? 0) > 0
      ? Math.max(0, Math.min(100, Math.floor(((modelState.bytes ?? 0) / Math.max(1, modelState.total ?? 1)) * 100)))
      : null

  const sourceChips: { value: MatchSource | null; label: string }[] = [
    { value: null, label: t('Any match') },
    { value: 'meaning', label: t('Meaning') },
    { value: 'name', label: t('Name') },
    { value: 'content', label: t('Content') },
    { value: 'symbol', label: t('Symbol') },
    { value: 'recent', label: t('Recent') },
  ]

  return (
    <div className="flex h-screen flex-col overflow-hidden select-none">
      {/* Unified macOS top chrome: traffic-light-aligned search row + category tabs row */}
      <div
        data-window-chrome=""
        onMouseDown={(e) => {
          if (e.button === 0 && canDragWindowHeaderFromTarget(e.target)) {
            appApi.startDragging().catch(() => {})
          }
        }}
        className={`relative z-10 shrink-0 transition-colors ${
          showHome
            ? 'border-b border-transparent'
            : 'border-b border-black/[0.05] dark:border-white/[0.07]'
        }`}
      >
        <header
          className={`flex items-center gap-3 px-4 pt-2.5 pb-2.5 ${mac ? 'pl-[86px]' : ''}`}
        >
          <div
            className="min-w-0 flex-1"
            onMouseDown={(e) => {
              const target = e.target as HTMLElement | null
              if (target?.hasAttribute('data-search-input') && snapshot.navigated) {
                selectResult(snapshot.selection, false).catch(() => {})
              }
            }}
          >
            <GlassInput
              size="md"
              material={inputLook.material}
              tint={inputLook.tint}
              blur={inputLook.blur}
              optics={inputLook.optics}
              className={`!w-full [&_[data-glass-drop]]:!text-neutral-800 dark:[&_[data-glass-drop]]:!text-neutral-100 ${inputLook.className}`}
              controller={inputCtrl}
              data-search-input=""
              start={<Search className="size-4 opacity-75" />}
              clearLabel={t('Clear Search')}
              placeholder={t(placeholderKeyFor(snapshot.mode))}
              value={inputValue}
              onValueChange={(next, details) => {
                const nativeEvent = details?.event as InputEvent | undefined
                onInputValueChange(
                  next,
                  Boolean(nativeEvent?.isComposing),
                  details?.reason,
                )
              }}
              onCompositionStart={onCompositionStart}
              onCompositionUpdate={(e) =>
                onCompositionUpdate((e.currentTarget as HTMLInputElement).value)
              }
              onCompositionEnd={(e) =>
                onCompositionEnd((e.currentTarget as HTMLInputElement).value)
              }
            />
          </div>

          {licenseStatus?.state === 'trial' && (
            <button
              type="button"
              onClick={() => setLicenseOpen(true)}
              title={t('Manage License')}
              className="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-full border border-[#007aff]/25 bg-white/65 px-3 text-[11.5px] font-medium text-[#0055cc] shadow-[inset_0_1px_0_rgba(255,255,255,0.8)] backdrop-blur-md transition-[background-color,transform] hover:bg-white/85 active:scale-[0.97] dark:border-sky-400/28 dark:bg-sky-400/16 dark:text-sky-100 dark:hover:bg-sky-400/24"
            >
              <KeyRound className="size-3.5 shrink-0" />
              <span className="whitespace-nowrap tabular-nums">
                {formatTrialRemaining(licenseStatus.trialRemainingSecs, lang)}
              </span>
            </button>
          )}

          <GlassButtonGroup
            size="md"
            material={btnGroupLook.material}
            tint={btnGroupLook.tint}
            className={btnGroupLook.className}
            aria-label={t('Search Options')}
          >
            <GlassButtonGroupItem
              aria-label={showPreview ? t('Hide Preview') : t('Show Preview')}
              aria-pressed={showPreview}
              title={showPreview ? t('Hide Preview') : t('Show Preview')}
              className={showPreview ? 'text-blue-600 dark:text-sky-300' : ''}
              onClick={() => setShowPreview((prev) => !prev)}
            >
              <PanelRight />
            </GlassButtonGroupItem>
            <GlassButtonGroupSeparator />
            <GlassButtonGroupItem
              aria-label={t(mac ? 'Settings (⌘,)' : 'Settings (Ctrl+,)')}
              title={t(mac ? 'Settings (⌘,)' : 'Settings (Ctrl+,)')}
              onClick={() => {
                setSettingsTab('general')
                setSettingsOpen(true)
              }}
            >
              <Settings />
            </GlassButtonGroupItem>
          </GlassButtonGroup>
        </header>

        {/* Category tabs + Filters popover */}
        <div
          className="flex items-center justify-between gap-3 px-4 pt-0.5 pb-2.5"
        >
          <div className="pointer-events-none -ml-4 -mr-3 -my-6 min-w-0 flex-1 overflow-x-auto pl-4 pr-3 py-6 [scrollbar-width:none]">
            <LiquidGlassTabs
              aria-label={t('All')}
              size="sm"
              appearance={appearance}
              resolvedTheme={resolvedTheme}
              className={`pointer-events-auto ${tabsLook.trackClassName}`}
              highlightClassName={tabsLook.highlightClassName}
              value={activeKindTab}
              onValueChange={(val) =>
                setKindFilter(val === 'all' ? null : val).catch(() => {})
              }
              options={kindTabs}
            />
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            {!showHome && (
              <button
                type="button"
                onClick={toggleLayout}
                title={useGrid ? t('Switch to List View') : t('Switch to Grid View')}
                aria-label={useGrid ? t('Switch to List View') : t('Switch to Grid View')}
                className="grid size-9 shrink-0 cursor-pointer place-items-center rounded-full border border-black/[0.07] bg-white/55 text-neutral-800 shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] backdrop-blur-md transition-[background-color,transform] hover:bg-white/80 active:scale-[0.96] dark:border-white/[0.14] dark:bg-white/[0.08] dark:text-white/90 dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.16)] dark:hover:bg-white/[0.15]"
              >
                {useGrid ? <List className="size-3.5" /> : <LayoutGrid className="size-3.5" />}
              </button>
            )}
            <SearchOptionsPopover
              mode={snapshot.mode}
              filters={snapshot.filters}
              resolvedTheme={resolvedTheme}
              appearance={appearance}
              onModeChange={(nextMode) => setMode(nextMode).catch(() => {})}
              onFiltersChange={(nextFilters) =>
                setFilters(nextFilters).catch(() => {})
              }
              onOpenSyntax={() => setSyntaxOpen(true)}
            />
          </div>
        </div>

        {/* Active filter pills */}
        {activeFilterChips.length > 0 && (
          <div className="flex flex-wrap items-center gap-1.5 px-4 pb-2">
            {activeFilterChips.map((chip) => (
              <span
                key={chip.id}
                className="inline-flex items-center gap-1 rounded-full border border-[#007aff]/28 bg-white/75 pl-2.5 pr-1 py-0.5 text-[11px] font-medium text-[#0055cc] shadow-[inset_0_1px_0_rgba(255,255,255,0.85),0_1px_3px_rgba(15,23,42,0.08)] backdrop-blur-md dark:border-sky-400/30 dark:bg-sky-400/20 dark:text-sky-100"
              >
                <span className="max-w-[180px] truncate">{chip.label}</span>
                <button
                  type="button"
                  aria-label={t('Clear')}
                  onClick={() => handleClearFilterChip(chip)}
                  className="grid size-4 cursor-pointer place-items-center rounded-full hover:bg-black/10 dark:hover:bg-white/15"
                >
                  <X className="size-2.5" />
                </button>
              </span>
            ))}
            {activeFilterChips.length >= 2 && (
              <button
                type="button"
                onClick={() => {
                  setMode('automatic').catch(() => {})
                  setFilters({ ...DEFAULT_FILTERS }).catch(() => {})
                  setSourceFilter(null).catch(() => {})
                }}
                className="cursor-pointer px-1.5 text-[11px] font-medium opacity-65 hover:opacity-100"
              >
                {t('Reset')}
              </button>
            )}
          </div>
        )}
      </div>

      {/* Dismissible macOS Full Disk Access banner */}
      {mac && snapshot.diskIndexStatus.fullDiskAccess === false && !fdaBannerDismissed && (
        <div className="mx-4 mt-2 flex shrink-0 flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-500/25 bg-amber-500/10 px-3.5 py-2 text-xs text-amber-900 dark:text-amber-200">
          <div className="flex min-w-0 items-center gap-2">
            <ShieldAlert className="size-4 shrink-0 text-amber-600 dark:text-amber-300" />
            <span className="truncate">
              {snapshot.diskIndexStatus.appFullDiskAccess
                ? t('Full Disk Access is granted — restart the search service to apply it.')
                : t('Grant Full Disk Access to unlock instant whole-disk filename & text search.')}
            </span>
          </div>
          <div className="flex items-center gap-1.5">
            {snapshot.diskIndexStatus.appFullDiskAccess ? (
              <button
                type="button"
                onClick={() => restartDiskIndex().catch(() => {})}
                className="inline-flex cursor-pointer items-center gap-1 rounded-full bg-amber-500/20 px-2.5 py-1 text-[11px] font-semibold hover:bg-amber-500/30"
              >
                <RotateCw className="size-3" />
                {t('Restart DiskIndex Service')}
              </button>
            ) : (
              <button
                type="button"
                onClick={() => appApi.openPrivacySettings().catch(() => {})}
                className="cursor-pointer rounded-full bg-amber-500/20 px-2.5 py-1 text-[11px] font-semibold hover:bg-amber-500/30"
              >
                {t('Open Privacy Settings…')}
              </button>
            )}
            <button
              type="button"
              aria-label={t('Dismiss')}
              onClick={() => setFdaBannerDismissed(true)}
              className="grid size-6 cursor-pointer place-items-center rounded-full hover:bg-black/10 dark:hover:bg-white/10"
            >
              <X className="size-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Main content area */}
      <main className="min-h-0 flex-1 overflow-hidden px-4 py-2">
        {showHome ? (
          <div
            data-home-empty=""
            className="flex h-full flex-col items-center justify-center px-6 pb-10 text-center"
          >
            <img
              src="/findex-app-icon.png"
              alt="Findex"
              className="size-16 rounded-[18px] shadow-[0_8px_24px_rgba(15,23,42,0.12)]"
            />
            <div className="mt-4 max-w-md space-y-1.5">
              <h1 className="text-[19px] font-semibold tracking-tight text-[var(--findex-fg)]">
                {t('Find a file, however you remember it')}
              </h1>
              <p className="text-[13px] leading-relaxed text-[var(--findex-fg-muted)]">
                {t('Search a name, words in a document, or describe what you’re looking for.')}
              </p>
            </div>

            {modelState?.state === 'downloading' && (
              <div className="mt-4 inline-flex items-center gap-2 rounded-full border border-[#007aff]/20 bg-[#007aff]/10 px-3.5 py-1 text-[11px] font-medium text-[#005fcc] dark:border-sky-400/25 dark:bg-sky-400/14 dark:text-sky-200">
                <Sparkles className="size-3.5 shrink-0" />
                <span>
                  {modelDownloadingPct != null
                    ? t('Filename search is ready · AI model downloading (%lld%%)', modelDownloadingPct)
                    : t('Filename search is ready · Preparing AI semantic model…')}
                </span>
              </div>
            )}

            {/* Starter prompt pills for immediate 0→1 discovery */}
            <div className="mt-5 flex max-w-xl flex-wrap justify-center gap-2">
              <button
                type="button"
                onClick={() => {
                  setMode('recent').catch(() => {})
                  inputCtrl.focus()
                }}
                className="cursor-pointer rounded-full border border-black/[0.07] bg-white/60 px-3 py-1 text-xs font-medium backdrop-blur-md transition-colors hover:bg-white/85 dark:border-white/[0.15] dark:bg-white/[0.08] dark:hover:bg-white/[0.14]"
              >
                {t('Recent files')}
              </button>
              <button
                type="button"
                onClick={() => {
                  setFilters({ ...snapshot.filters, mtime: '<7d' }).catch(() => {})
                  inputCtrl.focus()
                }}
                className="cursor-pointer rounded-full border border-black/[0.07] bg-white/60 px-3 py-1 text-xs font-medium backdrop-blur-md transition-colors hover:bg-white/85 dark:border-white/[0.15] dark:bg-white/[0.14] dark:hover:bg-white/[0.14]"
              >
                {t('Modified this week')}
              </button>
              <button
                type="button"
                onClick={() => {
                  setKindFilter('screenshots').catch(() => {})
                  setFilters({ ...snapshot.filters, type: 'image' }).catch(() => {})
                  inputCtrl.focus()
                }}
                className="cursor-pointer rounded-full border border-black/[0.07] bg-white/60 px-3 py-1 text-xs font-medium backdrop-blur-md transition-colors hover:bg-white/85 dark:border-white/[0.15] dark:bg-white/[0.14] dark:hover:bg-white/[0.14]"
              >
                {t('Screenshots')}
              </button>
              {snapshot.hasFolders && modelState?.state === 'ready' ? (
                <button
                  type="button"
                  onClick={() => {
                    commitQuery(t('invoice or receipt')).catch(() => {})
                    inputCtrl.focus()
                  }}
                  className="inline-flex cursor-pointer items-center gap-1 rounded-full border border-[#007aff]/20 bg-[#007aff]/10 px-3 py-1 text-xs font-medium text-[#005fcc] backdrop-blur-md transition-colors hover:bg-[#007aff]/18 dark:border-sky-400/25 dark:bg-sky-400/14 dark:text-sky-200 dark:hover:bg-sky-400/22"
                >
                  <Sparkles className="size-3" />
                  <span>{t('Try “invoice or receipt”')}</span>
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => {
                    setFilters({ ...snapshot.filters, git: 'modified' }).catch(() => {})
                    inputCtrl.focus()
                  }}
                  className="cursor-pointer rounded-full border border-black/[0.07] bg-white/60 px-3 py-1 text-xs font-medium backdrop-blur-md transition-colors hover:bg-white/85 dark:border-white/[0.15] dark:bg-white/[0.08] dark:hover:bg-white/[0.14]"
                >
                  {t('Modified in Git')}
                </button>
              )}
            </div>

            {snapshot.recentSearches.length > 0 && (
              <div className="mt-6 w-full max-w-lg border-t border-black/[0.06] pt-4 dark:border-white/[0.08]">
                <div className="mb-2.5 flex items-center justify-between px-1">
                  <span className="inline-flex items-center gap-1.5 text-[11px] font-medium opacity-55">
                    <Clock className="size-3" />
                    {t('Recent Searches')}
                  </span>
                  <button
                    type="button"
                    onClick={() => clearRecents().catch(() => {})}
                    className="cursor-pointer text-[11px] font-medium opacity-55 transition-opacity hover:opacity-100"
                  >
                    {t('Clear')}
                  </button>
                </div>
                <div className="flex flex-wrap justify-center gap-2">
                  {snapshot.recentSearches.map((recent) => (
                    <div
                      key={recent}
                      className="group inline-flex items-center rounded-full border border-black/[0.07] bg-white/65 pl-3 pr-1.5 py-1 text-xs font-medium backdrop-blur-md shadow-[inset_0_1px_0_rgba(255,255,255,0.8),0_1px_4px_rgba(15,23,42,0.06)] transition-colors hover:bg-white/85 dark:border-white/[0.16] dark:bg-white/[0.08] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_2px_8px_rgba(0,0,0,0.28)] dark:hover:bg-white/[0.14]"
                    >
                      <button
                        type="button"
                        title={recent}
                        onClick={() => {
                          commitQuery(recent).catch(() => {})
                          inputCtrl.focus()
                        }}
                        className="max-w-[200px] cursor-pointer truncate pr-1"
                      >
                        {recent}
                      </button>
                      <button
                        type="button"
                        aria-label={t('Remove from Recent Searches')}
                        onClick={() => removeRecent(recent).catch(() => {})}
                        className="grid size-4 cursor-pointer place-items-center rounded-full opacity-55 hover:bg-current/15 hover:opacity-100"
                      >
                        <X className="size-2.5" />
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {!snapshot.hasFolders && (
              <div className="mt-5">
                <GlassButton
                  size="sm"
                  material={btnLook.material}
                  tint={btnLook.tint}
                  className={btnLook.className}
                  icon={<FolderPlus />}
                  iconPosition="start"
                  onClick={() => setFolderPickerOpen(true)}
                >
                  {t('Add Folders for Meaning Search…')}
                </GlassButton>
              </div>
            )}
          </div>
        ) : (
          <div className="flex h-full min-h-0 w-full min-w-0 gap-3">
            {/* Scrollable plain-DOM result rows (O(1) WebGL2 budget) */}
            <div className="flex min-w-0 flex-1 flex-col gap-2">
              {snapshot.error && (
                <div className="rounded-2xl border border-amber-500/30 bg-amber-500/12 px-3.5 py-2 text-xs text-amber-800 dark:text-amber-200">
                  {snapshot.error}
                </div>
              )}

              {!snapshot.results.length && !snapshot.searching ? (
                <div className="flex flex-1 flex-col items-center justify-center gap-3 px-6 pb-8 text-center">
                  <div className="text-sm font-semibold">
                    {snapshot.mode === 'recent'
                      ? t('No recent files yet')
                      : t('No matching files')}
                  </div>
                  <p className="max-w-sm text-xs opacity-70">
                    {snapshot.mode === 'recent'
                      ? t('Files you open here and recent Git work appear here.')
                      : t('Try fewer filters, a shorter phrase, or words you remember from the file.')}
                  </p>

                  {modelState?.state === 'downloading' && (snapshot.mode === 'automatic' || snapshot.mode === 'meaning') && (
                    <p className="max-w-md rounded-xl bg-[#007aff]/10 px-3 py-1.5 text-[11px] text-[#005fcc] dark:bg-sky-400/14 dark:text-sky-200">
                      {t('AI semantic model is still downloading (%lld%%); only exact filename & text matches are active right now.', modelDownloadingPct ?? 0)}
                    </p>
                  )}
                  {modelState?.state === 'failed' && (snapshot.mode === 'automatic' || snapshot.mode === 'meaning') && (
                    <div className="flex flex-wrap items-center justify-center gap-2 rounded-xl bg-amber-500/12 px-3 py-2 text-[11px] text-amber-800 dark:text-amber-200">
                      <span>{t('AI semantic model failed to download.')}</span>
                      <button
                        type="button"
                        onClick={() => {
                          setSettingsTab('storage')
                          setSettingsOpen(true)
                        }}
                        className="cursor-pointer font-semibold underline"
                      >
                        {t('Fix in Storage Settings')}
                      </button>
                    </div>
                  )}
                  {!snapshot.hasFolders && (snapshot.mode === 'automatic' || snapshot.mode === 'meaning') && (
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={btnLook.className}
                      icon={<FolderPlus />}
                      iconPosition="start"
                      onClick={() => setFolderPickerOpen(true)}
                    >
                      {t('Add Folders for Meaning Search…')}
                    </GlassButton>
                  )}
                  {scopeOutsideSemantic && (
                    <div className="flex flex-wrap items-center justify-center gap-2 rounded-xl bg-current/[0.05] px-3 py-1.5 text-[11px] opacity-80">
                      <span>{t('This folder is outside your semantic index (filename & text only).')}</span>
                      <button
                        type="button"
                        onClick={() => setFilters({ ...snapshot.filters, scope: '' }).catch(() => {})}
                        className="cursor-pointer font-semibold text-[#0066e0] hover:underline dark:text-sky-300"
                      >
                        {t('Clear Folder Scope')}
                      </button>
                    </div>
                  )}

                  {(snapshot.kindFilter || snapshot.sourceFilter || hasActiveFilters) && (
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={btnLook.className}
                      onClick={() => {
                        setMode('automatic').catch(() => {})
                        setFilters({ ...DEFAULT_FILTERS }).catch(() => {})
                        setKindFilter(null).catch(() => {})
                        setSourceFilter(null).catch(() => {})
                      }}
                    >
                      {t('Reset')}
                    </GlassButton>
                  )}
                </div>
              ) : (
                <div
                  ref={listRef}
                  role="listbox"
                  aria-label="Search results"
                  className="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1 select-text"
                >
                  {useGrid ? (
                    <div className="grid grid-cols-2 gap-2.5 xl:grid-cols-3">
                      {snapshot.results.map((result) => (
                        <ResultGridCard
                          key={result.id}
                          result={result}
                          selected={selectedResult?.id === result.id}
                          onSelect={(id) => selectResult(id, true).catch(() => {})}
                          onOpen={handleOpen}
                          onContextMenu={handleRowContextMenu}
                        />
                      ))}
                    </div>
                  ) : (
                    snapshot.results.map((result) => (
                      <ResultRow
                        key={result.id}
                        result={result}
                        selected={selectedResult?.id === result.id}
                        onSelect={(id) => selectResult(id, true).catch(() => {})}
                        onOpen={handleOpen}
                        onContextMenu={handleRowContextMenu}
                      />
                    ))
                  )}

                  {snapshot.weakerCount > 0 && (
                    <button
                      type="button"
                      onClick={() => toggleWeaker().catch(() => {})}
                      className="flex w-full cursor-pointer items-center justify-between rounded-2xl border border-dashed border-black/12 px-3.5 py-2 text-xs opacity-75 transition-colors hover:bg-black/[0.04] dark:border-white/15 dark:hover:bg-white/[0.06]"
                    >
                      <span>
                        {snapshot.showWeaker
                          ? t('Hide Weaker Matches')
                          : t('Show Weaker Matches')}
                        {' '}
                        (
                        {snapshot.weakerCount === 1
                          ? t('1 weaker match')
                          : t('%lld weaker matches', snapshot.weakerCount)}
                        )
                      </span>
                      {snapshot.showWeaker ? (
                        <ChevronUp className="size-3.5" />
                      ) : (
                        <ChevronDown className="size-3.5" />
                      )}
                    </button>
                  )}

                  {snapshot.hasMore && (
                    <div className="flex justify-center py-2">
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        onClick={() => loadMore().catch(() => {})}
                      >
                        {t('Load More Files')}
                      </GlassButton>
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* Right preview GlassCard */}
            {showPreview && selectedResult && (
              <div className="flex w-[320px] min-w-0 shrink-0 lg:w-[360px] xl:w-[390px]">
                <PreviewDetail
                  result={selectedResult}
                  resolvedTheme={resolvedTheme}
                  appearance={appearance}
                  onOpen={handleOpen}
                  onReveal={handleReveal}
                  onCopyFile={handleCopyFile}
                  onCopyPath={handleCopyPath}
                  onUseScope={handleUseScope}
                  onQuickLook={() => setQuickPreviewOpen(true)}
                />
              </div>
            )}
          </div>
        )}
      </main>

      {/* Bottom footer bar */}
      <footer className="flex min-h-11 shrink-0 flex-wrap items-center justify-between gap-2 border-t border-black/[0.05] px-4 py-2 text-[11px] dark:border-white/[0.07]">
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <span className="truncate opacity-70">{statusText}</span>

          {!showHome && snapshot.results.length > 0 && (
            <div className="hidden items-center gap-1 sm:flex">
              {sourceChips.map((chip) => {
                const active = snapshot.sourceFilter === chip.value
                return (
                  <button
                    key={chip.label}
                    type="button"
                    onClick={() => setSourceFilter(chip.value).catch(() => {})}
                    className={`cursor-pointer rounded-full px-2.5 py-0.5 text-[10px] font-medium backdrop-blur-md transition-colors ${
                      active
                        ? 'bg-[var(--findex-accent)] text-[var(--findex-accent-fg)] shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_1px_4px_rgba(10,132,255,0.28)]'
                        : 'border border-black/[0.06] bg-white/45 opacity-80 shadow-[inset_0_1px_0_rgba(255,255,255,0.65)] hover:bg-white/70 hover:opacity-100 dark:border-white/[0.12] dark:bg-white/[0.07] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.14)] dark:hover:bg-white/[0.12]'
                    }`}
                  >
                    {chip.label}
                  </button>
                )
              })}
            </div>
          )}
        </div>

        <IndexStatusPopover
          status={snapshot.diskIndexStatus}
          appState={appState}
          hasFolders={snapshot.hasFolders}
          resolvedTheme={resolvedTheme}
          appearance={appearance}
          onRefreshStatus={() => refreshDiskIndexStatus().catch(() => {})}
          onRestartDiskIndex={() => restartDiskIndex().catch(() => {})}
          onOpenSettingsTab={(nextTab) => {
            setSettingsTab(nextTab)
            setSettingsOpen(true)
          }}
          onTogglePause={() => {
            appApi.pauseIndexing(!appState.paused).catch((err) => toast.error(String(err)))
          }}
        />
      </footer>

      <QuickPreviewDialog
        open={quickPreviewOpen}
        onOpenChange={setQuickPreviewOpen}
        result={selectedResult}
        resolvedTheme={resolvedTheme}
        appearance={appearance}
        canPrev={selectedIndex > 0}
        canNext={selectedIndex >= 0 && selectedIndex < snapshot.results.length - 1}
        onMove={(delta) => moveSelection(delta).catch(() => {})}
        onOpen={handleOpen}
        onReveal={handleReveal}
        onCopyFile={handleCopyFile}
        onCopyPath={handleCopyPath}
        onUseScope={handleUseScope}
      />

      <QuerySyntaxDialog
        open={syntaxOpen}
        onOpenChange={setSyntaxOpen}
        resolvedTheme={resolvedTheme}
        appearance={appearance}
        onInsertExample={(snippet) => {
          const next = inputValue ? `${inputValue.trimEnd()} ${snippet}` : snippet
          setMode('query').catch(() => {})
          commitQuery(next).catch(() => {})
          inputCtrl.focus()
        }}
      />

      {settingsOpen && (
        <div
          data-settings-overlay=""
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setSettingsOpen(false)
          }}
          className="fixed inset-0 z-40 flex items-center justify-center bg-black/22 p-4 backdrop-blur-[3px] dark:bg-black/42 sm:p-6"
        >
          <div
            className={`h-[min(86vh,700px)] w-full max-w-3xl overflow-hidden rounded-[28px] p-3 shadow-[0_24px_64px_rgba(15,23,42,0.22)] backdrop-blur-2xl dark:shadow-[0_28px_72px_rgba(0,0,0,0.55)] ${glassPopoverSurfaceClassFor(appearance)}`}
          >
            <SettingsView
              mode="embedded"
              initialTab={settingsTab}
              refreshToken={settingsRefreshToken}
              resolvedTheme={resolvedTheme}
              language={language}
              themeMode={themeMode}
              appearance={appearance}
              onClose={() => {
                setSettingsOpen(false)
                window.setTimeout(() => inputCtrl.focus(), 20)
              }}
              onOpenFolderPicker={() => setFolderPickerOpen(true)}
              licenseStatus={licenseStatus}
              onOpenLicense={() => {
                setSettingsOpen(false)
                setLicenseOpen(true)
              }}
              onLanguageChange={onLanguageChange}
              onThemeChange={onThemeChange}
              onAppearanceChange={onAppearanceChange}
            />
          </div>
        </div>
      )}

      <LicenseDialog
        open={(licenseOpen || licenseStatus?.state === 'expired') && !settingsOpen}
        dismissible={licenseStatus?.state !== 'expired'}
        status={licenseStatus}
        appearance={appearance}
        onClose={() => setLicenseOpen(false)}
        onStatusChange={(next) => {
          setLicenseStatus(next)
          if (next.unlocked && snapshot.query.trim()) {
            refresh().catch(() => {})
          }
        }}
        onOpenSettings={() => {
          setSettingsTab('general')
          setSettingsOpen(true)
        }}
      />

      <FolderPickerDialog
        open={folderPickerOpen}
        onOpenChange={setFolderPickerOpen}
        codeMode={false}
        resolvedTheme={resolvedTheme}
        appearance={appearance}
        onSaved={() => {
          setSettingsRefreshToken((n) => n + 1)
          refresh().catch(() => {})
        }}
      />

      <ResultContextMenu
        menu={contextMenu}
        appearance={appearance}
        onClose={() => setContextMenu(null)}
        onOpen={handleOpen}
        onQuickLook={(res) => {
          selectResult(res.id, true).catch(() => {})
          setQuickPreviewOpen(true)
        }}
        onReveal={handleReveal}
        onCopyFile={handleCopyFile}
        onCopyPath={handleCopyPath}
        onUseScope={handleUseScope}
      />

      {dragHovering && (
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-[#007aff]/10 p-6 backdrop-blur-[3px]">
          <div className="flex flex-col items-center gap-2 rounded-3xl border-2 border-dashed border-[#007aff]/60 bg-white/85 px-8 py-6 text-center shadow-xl dark:bg-[#111726]/85">
            <FolderPlus className="size-8 text-[#007aff] dark:text-sky-300" />
            <div className="text-sm font-semibold">
              {settingsOpen && settingsTab === 'folders'
                ? t('Drop folders to add to semantic search')
                : t('Drop a folder to search inside it')}
            </div>
          </div>
        </div>
      )}
    </div>
  )
}
