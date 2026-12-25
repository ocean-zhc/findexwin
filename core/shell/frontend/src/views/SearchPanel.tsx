import { createInputController } from '@ui-sdk/react/input'
import { ChevronDown, ChevronUp, ExternalLink, GripHorizontal, KeyRound, Lock, Maximize2, PanelRight, Search } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState, type MouseEvent as ReactMouseEvent } from 'react'
import { PreviewDetail } from '@/components/PreviewDetail'
import { QuickPreviewDialog } from '@/components/QuickPreviewDialog'
import { ResultContextMenu, type ContextMenuState } from '@/components/ResultContextMenu'
import { ResultRow } from '@/components/ResultRow'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import { GlassInput } from '@/components/liquid-glass/glass-input'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import { isEnterBlockedByIme, isEscapeBlockedByIme, isImeEvent } from '@/lib/ime'
import { shouldSpaceTriggerPreview } from '@/lib/keyboard'
import { canDragPanelFromTarget } from '@/lib/panelDrag'
import { appApi, isMacHost, isTauriRuntime, licenseApi } from '@/lib/tauri'
import {
  glassCardPropsFor,
  isFrostedAppearance,
  nativeFloatingGlassClassFor,
  searchInputPropsFor,
  type ResolvedTheme,
} from '@/lib/theme'
import type { AppearanceStyle, CombinedResultDto, LicenseStatus } from '@/lib/types'
import { useSession } from '@/lib/useSession'

export function SearchPanel({
  resolvedTheme = 'light',
  appearance = 'liquid-glass',
}: {
  resolvedTheme?: ResolvedTheme
  appearance?: AppearanceStyle
}) {
  const { t } = useI18n()
  const {
    snapshot,
    inputValue,
    composing,
    onCompositionStart,
    onCompositionUpdate,
    onInputValueChange,
    onCompositionEnd,
    commitQuery,
    setFilters,
    selectResult,
    moveSelection,
    toggleWeaker,
    openResult,
    revealResult,
    copyResult,
  } = useSession('panel')

  const [inputCtrl] = useState(createInputController)
  const [quickPreviewOpen, setQuickPreviewOpen] = useState(false)
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null)
  const [licenseStatus, setLicenseStatus] = useState<LicenseStatus | null>(null)
  const [showPanelPreview, setShowPanelPreview] = useState(() => {
    try {
      const saved = localStorage.getItem('findex:panelPreview')
      return saved === null ? true : saved === 'true'
    } catch {
      return true
    }
  })
  const [debugQueryTarget, setDebugQueryTarget] = useState<string | null>(null)
  const containerRef = useRef<HTMLDivElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const debugSentRef = useRef(false)

  const togglePanelPreview = useCallback(() => {
    setShowPanelPreview((prev) => {
      const next = !prev
      try {
        localStorage.setItem('findex:panelPreview', String(next))
      } catch {
        // Ignore storage errors in restricted webviews.
      }
      return next
    })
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

  const panelResults = useMemo(
    () => snapshot.results.slice(0, 10),
    [snapshot.results],
  )

  // Dynamically size spotlight panel height & Wayland clickable area
  const fillsPanel =
    typeof window !== 'undefined' &&
    new URLSearchParams(window.location.search).has('fills')
  const nativeGlass = isTauriRuntime() && isMacHost() && !fillsPanel
  const cardLook = glassCardPropsFor(appearance, resolvedTheme, nativeGlass)
  const inputLook = searchInputPropsFor(appearance, resolvedTheme)
  const frosted = isFrostedAppearance(appearance)

  const handlePanelMouseDown = useCallback(
    (e: ReactMouseEvent<HTMLDivElement>) => {
      if (fillsPanel || quickPreviewOpen || e.button !== 0 || !canDragPanelFromTarget(e.target)) {
        return
      }
      if (e.detail >= 2) {
        appApi.resetPanelPosition().catch(() => {})
        return
      }
      appApi.startDragging().catch(() => {})
    },
    [fillsPanel, quickPreviewOpen],
  )

  useEffect(() => {
    const el = containerRef.current
    if (!el) return
    const syncBounds = () => {
      const rect = el.getBoundingClientRect()
      const pad = nativeGlass ? 0 : 16
      const minH = nativeGlass ? 56 : 92
      if (quickPreviewOpen) {
        appApi.setPanelHeight(640).catch(() => {})
        appApi.setPanelArea(rect.left, rect.top, rect.width, 640).catch(() => {})
        return
      }
      const measured = Math.ceil(rect.height + pad)
      const clamped = Math.max(minH, Math.min(640, measured))
      appApi.setPanelHeight(clamped).catch(() => {})
      appApi.setPanelArea(rect.left, rect.top, rect.width, clamped).catch(() => {})
    }
    syncBounds()
    const observer = new ResizeObserver(syncBounds)
    observer.observe(el)
    return () => observer.disconnect()
  }, [nativeGlass, quickPreviewOpen, panelResults.length, showPanelPreview, snapshot.error, snapshot.recentSearches.length, snapshot.searching, licenseStatus?.state])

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

  // Subscribe to panel lifecycle events (panel-shown, debug-query)
  useEffect(() => {
    appApi
      .debugQuery()
      .then((q) => {
        if (q != null) {
          debugSentRef.current = false
          setDebugQueryTarget(q)
          commitQuery(q).catch(() => {})
        }
      })
      .catch(() => {})

    let unlistenShown: (() => void) | null = null
    let unlistenDebug: (() => void) | null = null
    appApi
      .onPanelShown(() => {
        setQuickPreviewOpen(false)
        window.setTimeout(() => inputCtrl.focus(), 20)
      })
      .then((fn) => {
        unlistenShown = fn
      })
    appApi
      .onDebugQuery((q) => {
        debugSentRef.current = false
        setDebugQueryTarget(q)
        commitQuery(q).catch(() => {})
      })
      .then((fn) => {
        unlistenDebug = fn
      })
    return () => {
      if (unlistenShown) unlistenShown()
      if (unlistenDebug) unlistenDebug()
    }
  }, [commitQuery, inputCtrl])

  // Emit debug_report for panel --debug-query
  useEffect(() => {
    if (debugQueryTarget === null || debugSentRef.current) return
    if (snapshot.searching || snapshot.query !== debugQueryTarget) return
    const timer = window.setTimeout(() => {
      if (debugSentRef.current) return
      debugSentRef.current = true
      const groups: Record<string, number> = {}
      for (const r of snapshot.results) {
        groups[r.kind] = (groups[r.kind] ?? 0) + 1
      }
      appApi
        .debugReport({
          selected: snapshot.selection,
          results: snapshot.results.length,
          groups,
          preview: selectedResult
            ? { id: selectedResult.id, tag: selectedResult.kind }
            : null,
          resultsNames: panelResults.map((r) => r.name),
        })
        .catch(() => {})
    }, 150)
    return () => window.clearTimeout(timer)
  }, [debugQueryTarget, panelResults, selectedResult, snapshot])

  useEffect(() => {
    const id = window.setTimeout(() => inputCtrl.focus(), 30)
    const onFocus = () => inputCtrl.focus()
    window.addEventListener('focus', onFocus)
    return () => {
      window.clearTimeout(id)
      window.removeEventListener('focus', onFocus)
    }
  }, [inputCtrl])

  useEffect(() => {
    if (!snapshot.selection || !listRef.current) return
    const target = listRef.current.querySelector<HTMLElement>(
      `[data-result-id="${CSS.escape(snapshot.selection)}"]`,
    )
    target?.scrollIntoView({ block: 'nearest' })
  }, [snapshot.selection])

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

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const mod = event.metaKey || event.ctrlKey
      const activeEl = document.activeElement as HTMLElement | null
      const activeTag = activeEl?.tagName
      const inTextInput =
        activeTag === 'INPUT' ||
        activeTag === 'TEXTAREA' ||
        Boolean(activeEl?.isContentEditable)
      const inSearchInput = Boolean(activeEl?.hasAttribute('data-search-input'))

      if (mod && event.key.toLowerCase() === 'p') {
        event.preventDefault()
        togglePanelPreview()
        return
      }

      if (mod && event.key.toLowerCase() === 'o') {
        event.preventDefault()
        appApi.openWindow(snapshot.query, snapshot.kindFilter ?? undefined).catch(() => {})
        return
      }

      if (mod && event.key.toLowerCase() === 'y' && selectedResult) {
        event.preventDefault()
        setQuickPreviewOpen((prev) => !prev)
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

      if (isEscapeBlockedByIme(event, composing)) return

      if (event.key === 'Escape') {
        if (event.defaultPrevented || document.querySelector('[data-glass-popup], [data-findex-popover]')) {
          return
        }
        event.preventDefault()
        if (quickPreviewOpen) {
          setQuickPreviewOpen(false)
        } else if (inputValue || snapshot.query) {
          commitQuery('').catch(() => {})
        } else {
          appApi.hidePanel().catch(() => {})
        }
        return
      }

      if (mod && event.key.toLowerCase() === 'c' && snapshot.navigated && selectedResult) {
        const textSel = window.getSelection()?.toString()
        if (!textSel) {
          event.preventDefault()
          if (event.altKey) handleCopyPath(selectedResult.id)
          else handleCopyFile(selectedResult.id)
        }
        return
      }

      if (quickPreviewOpen) return

      if (composing || isImeEvent(event)) return

      if (event.key === 'ArrowDown' && panelResults.length > 0) {
        event.preventDefault()
        moveSelection(1).catch(() => {})
        return
      }

      if (event.key === 'ArrowUp' && panelResults.length > 0) {
        event.preventDefault()
        moveSelection(-1).catch(() => {})
        return
      }

      if (isEnterBlockedByIme(event, composing)) return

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
    handleCopyFile,
    handleCopyPath,
    handleOpen,
    handleReveal,
    inputValue,
    moveSelection,
    panelResults.length,
    quickPreviewOpen,
    selectedResult,
    snapshot.kindFilter,
    snapshot.navigated,
    snapshot.query,
    togglePanelPreview,
  ])

  const hasQuery = Boolean(
    inputValue.trim() ||
      snapshot.query.trim() ||
      snapshot.mode === 'recent' ||
      snapshot.results.length > 0,
  )

  const handleRowContextMenu = useCallback(
    (event: ReactMouseEvent, result: CombinedResultDto) => {
      event.preventDefault()
      selectResult(result.id, true).catch(() => {})
      setContextMenu({ result, x: event.clientX, y: event.clientY })
    },
    [selectResult],
  )

  const showSplitPreview = hasQuery && panelResults.length > 0 && showPanelPreview && Boolean(selectedResult)

  const renderPanelRows = () => (
    <>
      {!panelResults.length && !snapshot.searching ? (
        <div className="py-5 text-center text-xs opacity-65">
          {t('No matching files')}
        </div>
      ) : (
        panelResults.map((result) => (
          <ResultRow
            key={result.id}
            compact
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
          className="flex w-full cursor-pointer items-center justify-between rounded-xl px-3 py-1.5 text-[11px] opacity-70 hover:bg-black/[0.05] dark:hover:bg-white/10"
        >
          <span>
            {snapshot.showWeaker
              ? t('Hide Weaker Matches')
              : t('Show Weaker Matches')}
          </span>
          {snapshot.showWeaker ? (
            <ChevronUp className="size-3.5" />
          ) : (
            <ChevronDown className="size-3.5" />
          )}
        </button>
      )}

      {(snapshot.results.length > panelResults.length || snapshot.hasMore) && (
        <button
          type="button"
          onClick={() =>
            appApi
              .openWindow(snapshot.query, snapshot.kindFilter ?? undefined)
              .catch(() => {})
          }
          className="flex w-full cursor-pointer items-center justify-center gap-1.5 rounded-xl bg-black/[0.04] px-3 py-1.5 text-[11px] font-medium opacity-80 hover:bg-black/[0.08] dark:bg-white/[0.06] dark:hover:bg-white/[0.12]"
        >
          <ExternalLink className="size-3" />
          <span>{t(isMacHost() ? 'Open them in the Findex window (⌘O shows everything)' : 'Open them in the Findex window (Ctrl+O shows everything)')}</span>
        </button>
      )}
    </>
  )

  const panelContent = (
    <>
      <div data-panel-input-shell="" className="flex w-full items-center gap-2">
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
            size="lg"
            material={inputLook.material}
            tint={inputLook.tint}
            blur={inputLook.blur}
            optics={inputLook.optics}
            className={`!w-full [&_[data-glass-drop]]:!text-neutral-800 dark:[&_[data-glass-drop]]:!text-neutral-100 ${inputLook.className}`}
            controller={inputCtrl}
            data-search-input=""
            start={
              <span
                data-panel-drag-handle=""
                title={!fillsPanel ? t('Drag to move · Double-click to center') : undefined}
                className={!fillsPanel ? 'flex cursor-grab items-center active:cursor-grabbing' : 'flex items-center'}
              >
                <Search className="size-4 opacity-75" />
              </span>
            }
            clearLabel={t('Clear Search')}
            placeholder={t('Search by name, content or meaning…')}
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
        <button
          type="button"
          title={showPanelPreview ? t('Hide Preview') : t('Show Preview')}
          aria-label={showPanelPreview ? t('Hide Preview') : t('Show Preview')}
          aria-pressed={showPanelPreview}
          onClick={togglePanelPreview}
          className={`grid size-10 shrink-0 cursor-pointer place-items-center rounded-2xl border backdrop-blur-md transition-[background-color,transform,color] duration-150 focus-visible:ring-2 focus-visible:ring-[#007aff]/60 active:scale-[0.96] ${
            showPanelPreview
              ? 'border-[#007aff]/30 bg-[#007aff]/12 text-[#0066e0] dark:border-sky-400/35 dark:bg-sky-400/16 dark:text-sky-200'
              : 'border-black/[0.07] bg-white/50 text-neutral-700 hover:bg-white/75 dark:border-white/[0.14] dark:bg-white/[0.08] dark:text-white/80 dark:hover:bg-white/[0.15]'
          }`}
        >
          <PanelRight className="size-4" />
        </button>
        <button
          type="button"
          title={t(isMacHost() ? 'Open in Full Window (⌘O)' : 'Open in Full Window (Ctrl+O)')}
          aria-label={t(isMacHost() ? 'Open in Full Window (⌘O)' : 'Open in Full Window (Ctrl+O)')}
          onClick={() =>
            appApi.openWindow(snapshot.query, snapshot.kindFilter ?? undefined).catch(() => {})
          }
          className="grid size-10 shrink-0 cursor-pointer place-items-center rounded-2xl border border-black/[0.07] bg-white/50 text-neutral-700 shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] backdrop-blur-md transition-[background-color,transform,color] duration-150 hover:bg-white/75 hover:text-neutral-950 focus-visible:ring-2 focus-visible:ring-[#007aff]/60 active:scale-[0.96] dark:border-white/[0.14] dark:bg-white/[0.08] dark:text-white/80 dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.16)] dark:hover:bg-white/[0.15] dark:hover:text-white"
        >
          <Maximize2 className="size-4" />
        </button>
      </div>

      {snapshot.error && (
        <div className="rounded-2xl bg-amber-500/15 px-3 py-1.5 text-xs text-amber-800 dark:text-amber-200">
          {snapshot.error}
        </div>
      )}

      {licenseStatus?.state === 'expired' && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-500/28 bg-amber-500/12 px-4 py-3 text-xs dark:border-amber-400/28 dark:bg-amber-400/14">
          <div className="flex min-w-0 items-center gap-2.5">
            <span className="grid size-8 shrink-0 place-items-center rounded-xl bg-amber-500/20 text-amber-700 dark:text-amber-200">
              <Lock className="size-4" />
            </span>
            <div className="min-w-0">
              <div className="font-semibold text-amber-900 dark:text-amber-100">
                {t('3-day free trial ended')}
              </div>
              <div className="truncate text-[11px] opacity-75">
                {t('Unlock Findex')}
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={() => licenseApi.openLicense().catch(() => {})}
            className="inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full bg-[#007aff] px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-[#006be0] dark:bg-[#0a84ff]"
          >
            <KeyRound className="size-3.5" />
            <span>{t('Enter License Key')}</span>
          </button>
        </div>
      )}

      {licenseStatus?.state !== 'expired' && !hasQuery && snapshot.recentSearches.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5 px-0.5">
          <span className="text-[10.5px] font-medium opacity-55">{t('Recent Searches')}</span>
          {snapshot.recentSearches.slice(0, 4).map((recent) => (
            <button
              key={recent}
              type="button"
              title={recent}
              onClick={() => {
                commitQuery(recent).catch(() => {})
                inputCtrl.focus()
              }}
              className="max-w-[160px] cursor-pointer truncate rounded-full border border-black/[0.07] bg-white/50 px-2.5 py-0.5 text-[11px] font-medium hover:bg-white/80 dark:border-white/[0.14] dark:bg-white/[0.08] dark:hover:bg-white/[0.15]"
            >
              {recent}
            </button>
          ))}
        </div>
      )}

      {licenseStatus?.state !== 'expired' && hasQuery &&
        (showSplitPreview && selectedResult ? (
          <div className="flex max-h-[420px] min-h-[280px] gap-2.5 cursor-default">
            <div
              ref={listRef}
              role="listbox"
              aria-label="Quick search results"
              className="w-[330px] shrink-0 space-y-1 overflow-y-auto pr-0.5"
            >
              {renderPanelRows()}
            </div>
            <div className="min-w-0 flex-1 overflow-hidden rounded-2xl border border-black/[0.06] bg-black/[0.025] p-3 dark:border-white/[0.09] dark:bg-white/[0.03]">
              <PreviewDetail
                result={selectedResult}
                variant="dialog"
                resolvedTheme={resolvedTheme}
                appearance={appearance}
                onOpen={handleOpen}
                onReveal={handleReveal}
                onCopyFile={handleCopyFile}
                onCopyPath={handleCopyPath}
                onUseScope={(folder) =>
                  setFilters({ ...snapshot.filters, scope: folder }).catch(() => {})
                }
                onQuickLook={() => setQuickPreviewOpen(true)}
              />
            </div>
          </div>
        ) : (
          <div
            ref={listRef}
            role="listbox"
            aria-label="Quick search results"
            className="max-h-[420px] cursor-default space-y-1 overflow-y-auto pr-0.5"
          >
            {renderPanelRows()}
          </div>
        ))}

      <div
        data-panel-drag-handle=""
        data-panel-drag-footer=""
        title={!fillsPanel ? t('Drag to move · Double-click to center') : undefined}
        className={`flex items-center justify-between gap-2 px-1 pt-0.5 text-[11px] opacity-60 ${!fillsPanel ? 'cursor-grab active:cursor-grabbing' : ''}`}
      >
        <span className="truncate">
          {t(isMacHost() ? '↩ Open · ⌘↩ Reveal · ␣ Quick Look · ⌘C Copy · ⌘O Full Window · Esc Close' : '↩ Open · Ctrl+↩ Reveal · ␣ Preview · Ctrl+C Copy · Ctrl+O Full Window · Esc Close')}
        </span>
        {!fillsPanel && (
          <GripHorizontal className="size-3.5 shrink-0 opacity-55" aria-hidden />
        )}
      </div>
    </>
  )

  return (
    <div
      className={
        nativeGlass
          ? 'w-full select-none'
          : 'flex min-h-screen w-full items-start justify-center p-2 select-none'
      }
    >
      <div
        ref={containerRef}
        onMouseDown={handlePanelMouseDown}
        className={nativeGlass ? 'w-full' : 'w-full max-w-[680px]'}
      >
        {nativeGlass ? (
          <div
            data-search-panel=""
            className={`flex w-full flex-col gap-2 overflow-hidden rounded-[26px] p-3 ring-1 ring-inset ${!fillsPanel ? 'cursor-grab active:cursor-grabbing' : ''} ${nativeFloatingGlassClassFor(appearance)}`}
          >
            {panelContent}
          </div>
        ) : (
          <GlassCard
            material={cardLook.material}
            blur={cardLook.blur ?? (frosted ? undefined : 10)}
            tint={cardLook.tint ?? (resolvedTheme === 'dark' ? 0.46 : 0.78)}
            optics={cardLook.optics}
            className={`glass-fallback-surface flex w-full flex-col gap-2 rounded-[26px] p-3 ${!fillsPanel ? 'cursor-grab active:cursor-grabbing' : ''} ${cardLook.className}`}
          >
            {panelContent}
          </GlassCard>
        )}
      </div>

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
        onUseScope={(folder) =>
          setFilters({ ...snapshot.filters, scope: folder }).catch(() => {})
        }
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
        onUseScope={(folder) =>
          setFilters({ ...snapshot.filters, scope: folder }).catch(() => {})
        }
      />
    </div>
  )
}
