import {
  CheckCircle2,
  Download,
  FolderOpen,
  KeyRound,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { FolderTreePicker } from '@/components/FolderTreePicker'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import { formatBytes, formatCount } from '@/lib/format'
import {
  canonPath,
  computeFinalFolders,
  formatDurationSeconds,
  pathKey,
  uniquePaths,
} from '@/lib/folderSelection'
import { canEscapeCloseOverlay } from '@/lib/keyboard'
import { canDragWindowHeaderFromTarget } from '@/lib/panelDrag'
import { shortcutKeyName, splitHotkeyCaps } from '@/lib/shortcut'
import { appApi, isMacHost } from '@/lib/tauri'
import { glassButtonPropsFor, glassCardPropsFor, type ResolvedTheme } from '@/lib/theme'
import type {
  AppearanceStyle,
  EstimateAnswer,
  ModelStateInfo,
  SetupInfo,
} from '@/lib/types'

interface SetupViewProps {
  codeMode: boolean
  resolvedTheme: ResolvedTheme
  appearance?: AppearanceStyle
}

type SetupPage = 'welcome' | 'folders' | 'shortcut' | 'ready'

export function SetupView({
  codeMode,
  resolvedTheme,
  appearance = 'liquid-glass',
}: SetupViewProps) {
  const { lang, t } = useI18n()
  const [info, setInfo] = useState<SetupInfo | null>(null)
  const [pages, setPages] = useState<SetupPage[]>(['welcome', 'folders', 'shortcut', 'ready'])
  const [pageIdx, setPageIdx] = useState(0)
  const [firstTime, setFirstTime] = useState(true)
  const [rows, setRows] = useState<string[]>([])
  const [chosen, setChosen] = useState<string[]>([])
  const [skipped, setSkipped] = useState<string[]>([])
  const [estimates, setEstimates] = useState<Map<string, EstimateAnswer>>(new Map())
  const [estimating, setEstimating] = useState(false)
  const [modelState, setModelState] = useState<ModelStateInfo>({ state: 'checking' })
  const [runtimeState, setRuntimeState] = useState<SetupInfo['state']>({})
  const [busy, setBusy] = useState(false)
  const [hotkeyVerified, setHotkeyVerified] = useState(false)
  const [recordingHotkey, setRecordingHotkey] = useState(false)
  const [pressedMods, setPressedMods] = useState<Set<string>>(new Set())
  const estimatesStartedRef = useRef(false)

  const currentPage = pages[pageIdx] ?? 'folders'

  const { finalFolders, finalSkips } = useMemo(
    () => computeFinalFolders(chosen, skipped),
    [chosen, skipped],
  )

  const runEstimate = useCallback(
    async (paths: string[]) => {
      if (!paths.length) return
      setEstimating(true)
      try {
        const answers = await appApi.estimate(paths, codeMode)
        setEstimates((prev) => {
          const next = new Map(prev)
          for (const ans of answers) next.set(pathKey(ans.folder), ans)
          return next
        })
      } catch {
        // Folder estimates can fail silently when permissions are pending.
      } finally {
        setEstimating(false)
      }
    },
    [codeMode],
  )

  useEffect(() => {
    appApi
      .setupInfo(codeMode)
      .then((res) => {
        setInfo(res)
        const isFirst = !res.setUp
        setFirstTime(isFirst)
        const nextPages: SetupPage[] = ['welcome', 'folders', 'shortcut', 'ready']
        setPages(nextPages)

        const allRows = uniquePaths([...(res.offered || []), ...(res.chosen || [])].map(canonPath))
        setRows(allRows)
        if (isFirst && !(res.chosen || []).length) {
          const initialChosen = (res.offered || [])
            .filter((p) => res.auto || !/[\\/]Downloads$/i.test(p))
            .map(canonPath)
          setChosen(initialChosen)
          setSkipped([])
        } else {
          setChosen((res.chosen || []).map(canonPath))
          setSkipped((res.skipped || []).map(canonPath))
        }
        if (res.model) setModelState(res.model)
        if (res.state) setRuntimeState(res.state)
        if (!isFirst) setPageIdx(1)
        const asked = new URLSearchParams(window.location.search).get('page') as SetupPage | null
        if (asked && nextPages.includes(asked)) {
          setPageIdx(nextPages.indexOf(asked))
        }
      })
      .catch((err) => toast.error(String(err)))

    let unlistenState: (() => void) | null = null
    let unlistenModel: (() => void) | null = null
    appApi.onState((p) => setRuntimeState(p as SetupInfo['state'])).then((f) => (unlistenState = f))
    appApi.onModel((p) => setModelState(p as unknown as ModelStateInfo)).then((f) => (unlistenModel = f))
    return () => {
      if (unlistenState) unlistenState()
      if (unlistenModel) unlistenModel()
    }
  }, [codeMode])

  // Refresh FDA permission state when returning from System Settings
  useEffect(() => {
    const onFocus = () => {
      appApi
        .setupInfo(codeMode)
        .then((res) => setInfo((prev) => (prev ? { ...prev, fullDiskAccess: res.fullDiskAccess, hotkeyConflict: res.hotkeyConflict } : res)))
        .catch(() => {})
    }
    window.addEventListener('focus', onFocus)
    return () => window.removeEventListener('focus', onFocus)
  }, [codeMode])

  // Interactive hotkey test on shortcut step
  useEffect(() => {
    if (currentPage !== 'shortcut' || recordingHotkey) {
      appApi.setHotkeyTestMode(false).catch(() => {})
      return
    }
    appApi.setHotkeyTestMode(true).catch(() => {})
    let unlistenTested: (() => void) | null = null
    appApi
      .onHotkeyTested(() => setHotkeyVerified(true))
      .then((fn) => {
        unlistenTested = fn
      })
    const syncMods = (e: KeyboardEvent) => {
      const next = new Set<string>()
      if (e.ctrlKey) next.add('⌃')
      if (e.altKey) next.add('⌥')
      if (e.shiftKey) next.add('⇧')
      if (e.metaKey) next.add('⌘')
      setPressedMods(next)
    }
    const clearMods = () => setPressedMods(new Set())
    window.addEventListener('keydown', syncMods)
    window.addEventListener('keyup', syncMods)
    window.addEventListener('blur', clearMods)
    return () => {
      appApi.setHotkeyTestMode(false).catch(() => {})
      if (unlistenTested) unlistenTested()
      window.removeEventListener('keydown', syncMods)
      window.removeEventListener('keyup', syncMods)
      window.removeEventListener('blur', clearMods)
    }
  }, [currentPage, recordingHotkey])

  // Inline shortcut recorder on shortcut step
  useEffect(() => {
    if (!recordingHotkey) return
    appApi.setHotkeyTestMode(false).catch(() => {})
    appApi.holdHotkey(true).catch(() => {})

    const finish = async (accel: string | null) => {
      setRecordingHotkey(false)
      if (accel) {
        try {
          const shown = await appApi.setHotkey(accel)
          setInfo((prev) => (prev ? { ...prev, hotkey: shown, hotkeyConflict: null } : prev))
          setHotkeyVerified(false)
        } catch (err) {
          toast.error(String(err))
        }
      }
      appApi.holdHotkey(false).catch(() => {})
    }

    const onKeyDown = (event: KeyboardEvent) => {
      event.preventDefault()
      event.stopPropagation()
      if (event.key === 'Escape') {
        finish(null)
        return
      }
      const key = shortcutKeyName(event.code)
      if (!key) return
      if (!event.ctrlKey && !event.altKey && !event.metaKey) {
        toast.info(t(mac ? 'Use ⌘, ⌥ or ⌃ with a key' : 'Use Ctrl, Alt or Shift with a key'))
        return
      }
      const accel = [
        event.ctrlKey && 'Ctrl',
        event.altKey && 'Alt',
        event.shiftKey && 'Shift',
        event.metaKey && 'Super',
        key,
      ]
        .filter(Boolean)
        .join('+')
      finish(accel)
    }

    const onBlur = () => finish(null)
    document.addEventListener('keydown', onKeyDown, true)
    window.addEventListener('blur', onBlur)
    return () => {
      document.removeEventListener('keydown', onKeyDown, true)
      window.removeEventListener('blur', onBlur)
      appApi.holdHotkey(false).catch(() => {})
    }
  }, [recordingHotkey, t])

  useEffect(() => {
    if (firstTime) return
    const onKeyDown = (event: KeyboardEvent) => {
      const mod = event.metaKey || event.ctrlKey
      if (mod && event.key.toLowerCase() === 'w') {
        event.preventDefault()
        appApi.closeWindow().catch(() => {})
        return
      }
      if (
        event.key === 'Escape' &&
        canEscapeCloseOverlay({
          defaultPrevented: event.defaultPrevented,
          composing: event.isComposing,
          isIme: event.keyCode === 229,
          hasOpenPopup: Boolean(document.querySelector('[data-glass-popup], [data-findex-popover]')),
        })
      ) {
        event.preventDefault()
        appApi.closeWindow().catch(() => {})
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [firstTime])

  useEffect(() => {
    if (currentPage === 'folders' && rows.length && !estimatesStartedRef.current) {
      estimatesStartedRef.current = true
      runEstimate(rows)
    }
  }, [currentPage, rows, runEstimate])

  const autoRanRef = useRef(false)
  useEffect(() => {
    if (!info?.auto || autoRanRef.current || busy) return
    const timer = window.setTimeout(() => {
      const nextBtn = document.querySelector<HTMLButtonElement>('[data-setup-next]')
      if (nextBtn && !nextBtn.disabled) {
        if (currentPage === 'ready') autoRanRef.current = true
        nextBtn.click()
      }
    }, 350)
    return () => window.clearTimeout(timer)
  }, [busy, currentPage, info?.auto, pageIdx, pages.length, finalFolders.length])

  const totalEstimate = useMemo(() => {
    let seconds = 0
    let bytes = 0
    for (const row of finalFolders) {
      const est = estimates.get(pathKey(row))
      if (est) {
        seconds += est.seconds ?? 0
        bytes += est.bytes ?? 0
      }
    }
    return { seconds, bytes }
  }, [estimates, finalFolders])

  const handleNext = async () => {
    if (currentPage === 'folders') {
      setBusy(true)
      try {
        if (codeMode) {
          await appApi.setCodeFolders(finalFolders, finalSkips)
        } else {
          await appApi.applySetupFolders(finalFolders, finalSkips)
        }
        if (!firstTime) {
          await appApi.closeWindow()
          return
        }
      } catch (err) {
        toast.error(String(err))
        setBusy(false)
        return
      }
      setBusy(false)
    }

    if (currentPage === 'ready') {
      setBusy(true)
      try {
        await appApi.finishSetup()
      } catch (err) {
        toast.error(String(err))
        setBusy(false)
      }
      return
    }

    setPageIdx((idx) => Math.min(pages.length - 1, idx + 1))
  }

  const handleBack = () => {
    if (!firstTime) {
      appApi.closeWindow().catch(() => {})
      return
    }
    setPageIdx((idx) => Math.max(0, idx - 1))
  }

  const mac = isMacHost()
  const cardLook = glassCardPropsFor(appearance, resolvedTheme, false)
  const btnLook = glassButtonPropsFor(appearance, resolvedTheme)

  return (
    <div
      className={`flex h-screen flex-col items-center justify-center overflow-hidden p-6 ${mac ? 'pt-10' : ''}`}
    >
      <GlassCard
        material={cardLook.material}
        tint={cardLook.tint}
        blur={cardLook.blur}
        optics={cardLook.optics}
        className={`glass-fallback-surface flex max-h-[90vh] w-full max-w-2xl flex-col gap-5 rounded-[30px] p-6 ${cardLook.className}`}
      >
        <div
          onMouseDown={(e) => {
            if (e.button === 0 && canDragWindowHeaderFromTarget(e.target)) {
              appApi.startDragging().catch(() => {})
            }
          }}
          className="flex items-center justify-between"
        >
          <div className="flex items-center gap-3">
            <img src="/findex-app-icon.png" alt="Findex" className="size-10 rounded-xl shadow-xs" />
            <div>
              <h1 className="text-lg font-semibold">
                {codeMode ? t('Code Folders') : t('Welcome to Findex')}
              </h1>
              <p className="text-xs opacity-65">
                {t('Step %lld of %lld', pageIdx + 1, pages.length)}
              </p>
            </div>
          </div>
          {!codeMode && (
            <div className="flex items-center gap-2">
              <span className="rounded-full bg-current/8 px-3 py-1 text-[11px] font-medium">
                {modelState.state === 'ready'
                  ? t('Ready')
                  : modelState.state === 'downloading'
                    ? modelState.switching
                      ? t('Switching mirror…')
                      : (modelState.bytes ?? 0) <= 0
                        ? t('Connecting to download source…')
                        : t(
                            'Downloading the model · %lld%%',
                            Math.floor(((modelState.bytes ?? 0) / Math.max(1, modelState.total ?? 1)) * 100),
                          )
                    : modelState.state === 'waiting'
                      ? t('Waiting for network')
                      : modelState.state === 'failed'
                        ? t('Download failed')
                        : t('Loading…')}
              </span>
              {modelState.state !== 'ready' && modelState.source !== 'hf-mirror' && (
                <GlassButton
                  size="sm"
                  material={btnLook.material}
                  tint={btnLook.tint}
                  className={btnLook.className}
                  onClick={() => {
                    appApi
                      .setModelSource('hf-mirror')
                      .then(() => toast.info(t('China Mirror (hf-mirror.com)')))
                      .catch((err) => toast.error(String(err)))
                  }}
                >
                  {t('Switch to China Mirror')}
                </GlassButton>
              )}
            </div>
          )}
        </div>

        {!codeMode && modelState.state === 'downloading' && (
          <div className="space-y-1">
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-black/[0.08] dark:bg-white/[0.12]">
              <div
                className="h-full rounded-full bg-[#007aff] transition-[width] duration-200"
                style={{
                  width: `${Math.max(
                    2,
                    Math.min(100, Math.floor(((modelState.bytes ?? 0) / Math.max(1, modelState.total ?? 1)) * 100)),
                  )}%`,
                }}
              />
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] opacity-65 tabular-nums">
              <span>
                {modelState.total
                  ? `${formatBytes(modelState.bytes ?? 0, lang)} / ${formatBytes(modelState.total, lang)}`
                  : t('Connecting to download source…')}
              </span>
              <span>{t('Instant filename & text search is already available.')}</span>
            </div>
          </div>
        )}

        {!codeMode && modelState.state === 'failed' && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-500/25 bg-amber-500/12 px-3 py-2 text-xs text-amber-900 dark:text-amber-200">
            <span className="min-w-0 flex-1 truncate">
              {modelState.message || t('Download failed')}
            </span>
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                onClick={() => appApi.downloadModel().catch((err) => toast.error(String(err)))}
                className="inline-flex cursor-pointer items-center gap-1 rounded-full bg-black/8 px-2.5 py-1 text-[11px] font-medium hover:bg-black/14 dark:bg-white/12 dark:hover:bg-white/20"
              >
                <RefreshCw className="size-3" />
                {t('Retry')}
              </button>
              {modelState.source !== 'hf-mirror' && (
                <button
                  type="button"
                  onClick={() =>
                    appApi
                      .setModelSource('hf-mirror')
                      .then(() => toast.info(t('China Mirror (hf-mirror.com)')))
                      .catch((err) => toast.error(String(err)))
                  }
                  className="inline-flex cursor-pointer items-center gap-1 rounded-full bg-black/8 px-2.5 py-1 text-[11px] font-medium hover:bg-black/14 dark:bg-white/12 dark:hover:bg-white/20"
                >
                  <Download className="size-3" />
                  {t('Switch to China Mirror')}
                </button>
              )}
              <button
                type="button"
                onClick={() =>
                  appApi
                    .importModelFiles()
                    .then((res) => {
                      if (!res.cancelled && res.ready) toast.success(t('Model imported and ready'))
                    })
                    .catch((err) => toast.error(String(err)))
                }
                className="inline-flex cursor-pointer items-center gap-1 rounded-full bg-black/8 px-2.5 py-1 text-[11px] font-medium hover:bg-black/14 dark:bg-white/12 dark:hover:bg-white/20"
              >
                <FolderOpen className="size-3" />
                {t('Import Local Model…')}
              </button>
            </div>
          </div>
        )}

        <div className="min-h-0 flex-1 space-y-4 overflow-x-hidden overflow-y-auto pr-1">
          {currentPage === 'welcome' && (
            <div className="space-y-4">
              <div className="space-y-1">
                <h2 className="text-base font-semibold">{t('Describe it. Dig it up.')}</h2>
                <p className="text-xs leading-relaxed opacity-75">
                  {t(mac ? 'Findex reads the folders you choose and keeps what it learns in its index, on this Mac. It goes online only to download its model, once, and to check for updates (General), which sends nothing about your files.' : 'Findex reads the folders you choose and keeps what it learns in its index, on this PC. It goes online only to download its model, once, and to check for updates (General), which sends nothing about your files.')}
                </p>
              </div>
              <div className="grid gap-2.5 sm:grid-cols-3 text-xs">
                <div className="rounded-2xl bg-current/[0.05] p-3.5 space-y-1">
                  <div className="font-semibold">{t('Screenshots and photos')}</div>
                  <p className="opacity-70">{t('“that payment error”, “the zebra”, “whiteboard from Tuesday”')}</p>
                </div>
                <div className="rounded-2xl bg-current/[0.05] p-3.5 space-y-1">
                  <div className="font-semibold">{t('PDFs and documents')}</div>
                  <p className="opacity-70">{t('“the clause about pets in the lease”, “flight receipt”')}</p>
                </div>
                <div className="rounded-2xl bg-current/[0.05] p-3.5 space-y-1">
                  <div className="font-semibold">{t('Moments inside audio and video')}</div>
                  <p className="opacity-70">{t('“where they talk about sleep”, “the part with the drums”')}</p>
                </div>
              </div>
            </div>
          )}

          {currentPage === 'folders' && (
            <FolderTreePicker
              codeMode={codeMode}
              rows={rows}
              chosen={chosen}
              skipped={skipped}
              estimates={estimates}
              estimating={estimating}
              resolvedTheme={resolvedTheme}
              appearance={appearance}
              onRowsChange={setRows}
              onSelectionChange={(nextChosen, nextSkipped) => {
                setChosen(nextChosen)
                setSkipped(nextSkipped)
              }}
              onEstimate={runEstimate}
            />
          )}

          {currentPage === 'shortcut' && (
            <div className="space-y-4 py-4 text-center">
              <div
                className={`mx-auto grid size-12 place-items-center rounded-2xl transition-colors ${
                  hotkeyVerified
                    ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-300'
                    : 'bg-current/10'
                }`}
              >
                {hotkeyVerified ? <CheckCircle2 className="size-6" /> : <KeyRound className="size-6" />}
              </div>
              <div className="space-y-1">
                <h2 className="text-base font-semibold">{t('Open Findex from anywhere')}</h2>
                <p className="mx-auto max-w-md text-xs opacity-70">
                  {hotkeyVerified
                    ? t('Shortcut works! Press it anytime from any app.')
                    : t('Try pressing the shortcut below right now to verify it works.')}
                </p>
              </div>

              <div className="flex items-center justify-center gap-2">
                {splitHotkeyCaps(info?.hotkey || (mac ? '⇧⌘Space' : 'Ctrl+Shift+Space')).map((cap) => {
                  const lit = hotkeyVerified || pressedMods.has(cap)
                  return (
                    <kbd
                      key={cap}
                      className={`inline-flex min-w-11 items-center justify-center rounded-xl border px-3.5 py-2 font-mono text-sm font-semibold transition-all duration-150 ${
                        hotkeyVerified
                          ? 'border-emerald-500/40 bg-emerald-500/15 text-emerald-700 shadow-[0_0_16px_rgba(16,185,129,0.25)] dark:text-emerald-200'
                          : lit
                            ? 'scale-[0.96] border-[#007aff]/50 bg-[#007aff]/15 text-[#0066e0] shadow-[0_0_14px_rgba(0,122,255,0.22)] dark:text-sky-200'
                            : 'border-black/12 bg-black/[0.04] shadow-[0_2px_0_rgba(15,23,42,0.08)] dark:border-white/18 dark:bg-white/10 dark:shadow-[0_2px_0_rgba(0,0,0,0.35)]'
                      }`}
                    >
                      {cap}
                    </kbd>
                  )
                })}
              </div>

              {info?.hotkeyConflict && (
                <div className="mx-auto max-w-md rounded-2xl border border-amber-500/30 bg-amber-500/12 px-3 py-2 text-xs text-amber-800 dark:text-amber-200">
                  {info.hotkeyConflict}
                </div>
              )}

              {info?.shortcut?.method === 'grab' && (
                <div>
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={btnLook.className}
                    onClick={() => setRecordingHotkey((prev) => !prev)}
                  >
                    {recordingHotkey ? t('Press the new shortcut…') : t('Change Shortcut')}
                  </GlassButton>
                </div>
              )}
            </div>
          )}

          {currentPage === 'ready' && (
            <div className="space-y-4 py-2 text-center">
              <div className="mx-auto grid size-12 place-items-center rounded-2xl bg-current/10">
                <Sparkles className="size-6" />
              </div>
              <h2 className="text-base font-semibold">{t("You're all set")}</h2>

              <div className="mx-auto grid max-w-md gap-2 text-left text-xs">
                <div className="flex items-center justify-between gap-2 rounded-2xl border border-black/8 bg-black/[0.03] px-3.5 py-2.5 dark:border-white/10 dark:bg-white/[0.04]">
                  <span className="font-medium">{t('Instant file & text search')}</span>
                  <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                    {t('Ready now')}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2 rounded-2xl border border-black/8 bg-black/[0.03] px-3.5 py-2.5 dark:border-white/10 dark:bg-white/[0.04]">
                  <span className="font-medium">{t('AI semantic search')}</span>
                  <span
                    className={`rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
                      modelState.state === 'ready'
                        ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                        : modelState.state === 'failed'
                          ? 'bg-red-500/15 text-red-600 dark:text-red-300'
                          : 'bg-[#007aff]/14 text-[#0066e0] dark:text-sky-300'
                    }`}
                  >
                    {modelState.state === 'ready'
                      ? t('Ready')
                      : modelState.state === 'downloading'
                        ? t(
                            'Downloading the model · %lld%%',
                            Math.floor(((modelState.bytes ?? 0) / Math.max(1, modelState.total ?? 1)) * 100),
                          )
                        : modelState.state === 'failed'
                          ? t('Download failed')
                          : t('Loading…')}
                  </span>
                </div>
              </div>

              {mac && info?.fullDiskAccess === false && (
                <div className="mx-auto flex max-w-md flex-col items-start gap-2 rounded-2xl border border-amber-500/25 bg-amber-500/10 px-4 py-3 text-left text-xs">
                  <div className="flex items-center gap-1.5 font-semibold text-amber-800 dark:text-amber-200">
                    <ShieldAlert className="size-4 shrink-0" />
                    <span>{t('Optional: Grant Full Disk Access')}</span>
                  </div>
                  <p className="leading-relaxed opacity-80">
                    {t('Without it, Findex searches your chosen folders. With it, instant whole-disk filename & text search unlocks.')}
                  </p>
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={btnLook.className}
                    onClick={() => appApi.openPrivacySettings().catch(() => {})}
                  >
                    {t('Open Privacy Settings…')}
                  </GlassButton>
                </div>
              )}

              {mac && info?.fullDiskAccess === true && (
                <div className="mx-auto inline-flex items-center gap-1.5 rounded-full bg-emerald-500/12 px-3 py-1 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                  <ShieldCheck className="size-3.5" />
                  <span>{t('Full Disk Access granted')}</span>
                </div>
              )}

              <div className="mx-auto max-w-md space-y-2 text-xs opacity-75">
                <p>
                  {runtimeState?.line ||
                    (runtimeState?.searchable
                      ? t('%@ files', formatCount(runtimeState.searchable, lang))
                      : t('Loading…'))}
                </p>
                {runtimeState?.progress != null && (
                  <div className="h-2 w-full overflow-hidden rounded-full bg-current/10">
                    <div
                      className="h-full rounded-full bg-[var(--findex-accent)] transition-[width] duration-300"
                      style={{ width: `${Math.round(100 * runtimeState.progress)}%` }}
                    />
                  </div>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-current/10 pt-3">
          <div className="text-xs opacity-70">
            {currentPage === 'folders' && finalFolders.length > 0
              ? t('First pass: about %@', formatDurationSeconds(totalEstimate.seconds))
              : ''}
          </div>
          <div className="flex items-center gap-2">
            {(firstTime ? pageIdx > 0 && pageIdx < pages.length - 1 : true) && (
              <GlassButton
                size="sm"
                material={btnLook.material}
                tint={btnLook.tint}
                className={btnLook.className}
                onClick={handleBack}
              >
                {firstTime ? t('Back') : t('Cancel')}
              </GlassButton>
            )}
            <GlassButton
              size="sm"
              material="tinted"
              data-setup-next=""
              className="bg-blue-600 text-white"
              disabled={busy || (!codeMode && currentPage === 'folders' && !finalFolders.length)}
              onClick={handleNext}
            >
              {firstTime
                ? pageIdx === pages.length - 1
                  ? t('Done')
                  : currentPage === 'folders'
                    ? t('Start Indexing')
                    : t('Continue')
                : t('Done')}
            </GlassButton>
          </div>
        </div>
      </GlassCard>
    </div>
  )
}
