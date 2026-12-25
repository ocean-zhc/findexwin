import {
  ArrowLeft,
  BadgeCheck,
  ChevronDown,
  Copy,
  Download,
  FolderOpen,
  FolderPlus,
  KeyRound,
  Lock,
  Minus,
  Pause,
  Play,
  RefreshCw,
  Shield,
  SlidersHorizontal,
  Sparkles,
  X,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Switch } from '@/components/liquid-glass/controls/Switch'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import { GlassInput } from '@/components/liquid-glass/glass-input'
import { GlassSelect } from '@/components/liquid-glass/glass-select'
import { LicenseDialog } from '@/components/LicenseDialog'
import { LiquidGlassTabs } from '@/components/LiquidGlassTabs'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import { basenameOf, formatBytes, formatCount, formatTrialRemaining } from '@/lib/format'
import { canEscapeCloseOverlay } from '@/lib/keyboard'
import { canDragWindowHeaderFromTarget } from '@/lib/panelDrag'
import { shortcutKeyName } from '@/lib/shortcut'
import { appApi, isMacHost, isWindowsHost, licenseApi } from '@/lib/tauri'
import {
  glassButtonPropsFor,
  glassCardPropsFor,
  glassTabsClassFor,
  searchInputPropsFor,
  type ResolvedTheme,
} from '@/lib/theme'
import type {
  AppearanceStyle,
  AppRuntimeState,
  Language,
  LicenseStatus,
  ModelSource,
  ModelStateInfo,
  RootSummary,
  SettingsInfo,
  ThemeMode,
  WebsiteUpdateStatus,
} from '@/lib/types'

export type SettingsTab = 'general' | 'folders' | 'storage'

const SETTINGS_CARD_SHADOW =
  '[&>span[aria-hidden]]:!shadow-[0_4px_14px_rgba(15,23,42,0.06)] dark:[&>span[aria-hidden]]:!shadow-[0_6px_18px_rgba(0,0,0,0.28)]'

interface SettingsViewProps {
  resolvedTheme: ResolvedTheme
  language: Language
  themeMode: ThemeMode
  appearance: AppearanceStyle
  mode?: 'window' | 'embedded'
  initialTab?: SettingsTab
  refreshToken?: number
  onClose?: () => void
  onOpenFolderPicker?: () => void
  licenseStatus?: LicenseStatus | null
  onOpenLicense?: () => void
  onLanguageChange: (lang: Language) => void
  onThemeChange: (theme: ThemeMode) => void
  onAppearanceChange: (appearance: AppearanceStyle) => void
}

const APPEARANCE_OPTIONS: readonly {
  value: AppearanceStyle
  labelKey: string
  pillCls: string
}[] = [
  {
    value: 'liquid-glass-clear',
    labelKey: 'Liquid Glass · Clear',
    pillCls:
      'border border-white/75 bg-gradient-to-b from-white/25 via-white/10 to-white/20 shadow-[inset_0_1px_0_rgba(255,255,255,0.85),inset_0_-1px_0_rgba(255,255,255,0.45),0_4px_12px_rgba(15,23,42,0.22)]',
  },
  {
    value: 'liquid-glass',
    labelKey: 'Liquid Glass',
    pillCls:
      'border border-white/80 bg-gradient-to-b from-white/42 via-white/18 to-white/30 backdrop-blur-[3px] shadow-[inset_0_1px_0_rgba(255,255,255,0.9),0_4px_12px_rgba(15,23,42,0.22)]',
  },
  {
    value: 'frosted-clear',
    labelKey: 'Frosted Glass · Clear',
    pillCls:
      'border border-white/18 bg-[#162244]/45 backdrop-blur-md shadow-[0_3px_10px_rgba(10,16,36,0.24)]',
  },
  {
    value: 'frosted',
    labelKey: 'Frosted Glass',
    pillCls:
      'border border-white/12 bg-[#141d38]/76 backdrop-blur-xl shadow-[0_3px_10px_rgba(10,16,36,0.3)]',
  },
]

function formatClock(minutes: number): string {
  const hrs = Math.trunc(minutes / 60) % 24
  const mins = minutes % 60
  return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}`
}

function parseClock(value: string, fallback: number): number {
  const match = /^(\d{1,2}):(\d{2})/.exec(value)
  return match ? Number(match[1]) * 60 + Number(match[2]) : fallback
}

function samePath(a: string, b: string): boolean {
  const norm = (p: string) => p.replaceAll('\\', '/').replace(/\/$/, '')
  return isWindowsHost() ? norm(a).toLowerCase() === norm(b).toLowerCase() : norm(a) === norm(b)
}

export function SettingsView({
  resolvedTheme,
  language,
  themeMode,
  appearance,
  mode = 'window',
  initialTab: initialTabProp,
  refreshToken,
  onClose,
  onOpenFolderPicker,
  licenseStatus: licenseStatusProp,
  onOpenLicense,
  onLanguageChange,
  onThemeChange,
  onAppearanceChange,
}: SettingsViewProps) {
  const { lang, t } = useI18n()
  const mac = isMacHost()
  const embedded = mode === 'embedded'
  const cardLook = glassCardPropsFor(appearance, resolvedTheme, false)
  const btnLook = glassButtonPropsFor(appearance, resolvedTheme)
  const inputLook = searchInputPropsFor(appearance, resolvedTheme)
  const tabsLook = glassTabsClassFor(appearance)
  const initialTab = useMemo<SettingsTab>(() => {
    if (initialTabProp) return initialTabProp
    const asked = new URLSearchParams(window.location.search).get('tab')
    if (asked === 'folders' || asked === 'storage') return asked
    return 'general'
  }, [initialTabProp])

  const [tab, setTab] = useState<SettingsTab>(initialTab)
  useEffect(() => {
    if (initialTabProp) setTab(initialTabProp)
  }, [initialTabProp])
  const [info, setInfo] = useState<SettingsInfo | null>(null)
  const [summaries, setSummaries] = useState<RootSummary[]>([])
  const [skipTypesDraft, setSkipTypesDraft] = useState('')
  const [modelSource, setModelSource] = useState<ModelSource>('auto')
  const [customMirrorDraft, setCustomMirrorDraft] = useState('')
  const [importingModel, setImportingModel] = useState(false)
  const [aboutExpanded, setAboutExpanded] = useState(false)
  const [advancedExpanded, setAdvancedExpanded] = useState(false)
  const [recordingHotkey, setRecordingHotkey] = useState(false)
  const [removingFolder, setRemovingFolder] = useState<string | null>(null)
  const [localLicense, setLocalLicense] = useState<LicenseStatus | null>(null)
  const [licenseDialogOpen, setLicenseDialogOpen] = useState(false)
  const [updateStatus, setUpdateStatus] = useState<WebsiteUpdateStatus | null>(null)
  const [checkingUpdate, setCheckingUpdate] = useState(false)
  const debugSentRef = useRef(false)

  useEffect(() => {
    let active = true
    appApi
      .checkWebsiteUpdate()
      .then((res) => {
        if (active) setUpdateStatus(res)
      })
      .catch(() => {})
    return () => {
      active = false
    }
  }, [])

  const handleUpdateAction = useCallback(async () => {
    if (checkingUpdate) return
    if (updateStatus?.updateAvailable) {
      try {
        await appApi.openUpdateDownload(updateStatus.downloadUrl)
        toast.success(t('Opening download for Findex %@…', updateStatus.latestVersion || ''))
      } catch (err) {
        toast.error(String(err))
      }
      return
    }
    setCheckingUpdate(true)
    try {
      const res = await appApi.checkWebsiteUpdate()
      setUpdateStatus(res)
      if (res.updateAvailable) {
        await appApi.openUpdateDownload(res.downloadUrl)
        toast.success(t('Opening download for Findex %@…', res.latestVersion || ''))
      } else if (res.error) {
        toast.error(
          t('Failed to check updates. Visit findexmac.com to download the latest version.'),
        )
      } else {
        toast.info(t('Already up to date (Findex %@)', res.latestVersion || res.currentVersion))
      }
    } catch (err) {
      toast.error(String(err))
    } finally {
      setCheckingUpdate(false)
    }
  }, [checkingUpdate, t, updateStatus])

  const activeLicense = licenseStatusProp ?? localLicense
  useEffect(() => {
    if (licenseStatusProp !== undefined) return
    let active = true
    let unlisten: (() => void) | null = null
    licenseApi
      .status()
      .then((res) => {
        if (active) setLocalLicense(res)
      })
      .catch(() => {})
    licenseApi
      .onLicenseChanged((next) => {
        if (active) setLocalLicense(next)
      })
      .then((fn) => {
        if (active) unlisten = fn
        else fn()
      })
    return () => {
      active = false
      if (unlisten) unlisten()
    }
  }, [licenseStatusProp])

  const loadSummaries = useCallback(() => {
    appApi
      .summaries(false)
      .then((res) => {
        setSummaries(res.roots || [])
      })
      .catch(() => {})
  }, [])

  const refresh = useCallback(async () => {
    try {
      const next = await appApi.settingsInfo()
      setInfo(next)
      setSkipTypesDraft((next.skipTypes || []).join(', '))
      setModelSource((next.modelSource as ModelSource) || 'auto')
      setCustomMirrorDraft(next.modelMirrorUrl || '')
      if (next.debug && !debugSentRef.current) {
        debugSentRef.current = true
        appApi
          .debugReport({
            settings: true,
            hotkey: next.hotkey,
            openAtLogin: next.openAtLogin,
            canOpenAtLogin: next.canOpenAtLogin,
            folders: next.folders,
          })
          .catch(() => {})
      }
      if (tab === 'folders') loadSummaries()
    } catch (err) {
      toast.error(String(err))
    }
  }, [loadSummaries, tab])

  useEffect(() => {
    refresh()
    const onFocus = () => refresh()
    window.addEventListener('focus', onFocus)

    let unlistenState: (() => void) | null = null
    let unlistenModel: (() => void) | null = null
    let summaryTimer: number | null = null
    appApi
      .onState((payload) => {
        setInfo((prev) => (prev ? { ...prev, state: payload as SettingsInfo['state'] } : prev))
        if (tab === 'folders' && !summaryTimer) {
          summaryTimer = window.setTimeout(() => {
            summaryTimer = null
            loadSummaries()
          }, 2000)
        }
      })
      .then((fn) => {
        unlistenState = fn
      })
    appApi
      .onModel((payload) => {
        const nextModel = payload as unknown as ModelStateInfo
        setInfo((prev) =>
          prev
            ? {
                ...prev,
                state: { ...prev.state, model: nextModel },
              }
            : prev,
        )
        if (nextModel.state === 'ready') {
          refresh()
        }
      })
      .then((fn) => {
        unlistenModel = fn
      })

    return () => {
      window.removeEventListener('focus', onFocus)
      if (unlistenState) unlistenState()
      if (unlistenModel) unlistenModel()
      if (summaryTimer) window.clearTimeout(summaryTimer)
    }
  }, [loadSummaries, refresh, tab])

  useEffect(() => {
    if (tab === 'folders') loadSummaries()
  }, [loadSummaries, tab])

  useEffect(() => {
    if (refreshToken != null && refreshToken > 0) {
      refresh()
    }
  }, [refresh, refreshToken])

  // Keyboard dismissal (Escape, ⌘W, ⌘,) when not recording a shortcut
  useEffect(() => {
    if (recordingHotkey) return
    const onKeyDown = (event: KeyboardEvent) => {
      const mod = event.metaKey || event.ctrlKey
      if (mod && event.key.toLowerCase() === 'w') {
        event.preventDefault()
        appApi.closeWindow().catch(() => {})
        return
      }
      if (embedded && mod && event.key === ',') {
        event.preventDefault()
        onClose?.()
        return
      }
      if (event.key !== 'Escape') return
      if (
        !canEscapeCloseOverlay({
          defaultPrevented: event.defaultPrevented,
          composing: event.isComposing,
          isIme: event.keyCode === 229,
          hasOpenPopup: Boolean(document.querySelector('[data-glass-popup], [data-findex-popover]')),
          recordingHotkey,
        })
      ) {
        return
      }
      const activeEl = document.activeElement as HTMLElement | null
      if (activeEl && (activeEl.tagName === 'INPUT' || activeEl.tagName === 'TEXTAREA')) {
        event.preventDefault()
        activeEl.blur()
        return
      }
      event.preventDefault()
      if (embedded) {
        onClose?.()
      } else {
        appApi.closeWindow().catch(() => {})
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [embedded, onClose, recordingHotkey])

  // Global key capture when recording a shortcut
  useEffect(() => {
    if (!recordingHotkey) return
    appApi.holdHotkey(true).catch(() => {})

    const finish = async (accel: string | null) => {
      setRecordingHotkey(false)
      if (accel) {
        try {
          const shown = await appApi.setHotkey(accel)
          setInfo((prev) => (prev ? { ...prev, hotkey: shown } : prev))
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

  const state: AppRuntimeState = info?.state ?? {}
  const modelState: ModelStateInfo = state.model ?? { state: '' }
  const modelPct = modelState.total
    ? Math.max(0, Math.min(100, Math.floor((100 * (modelState.bytes ?? 0)) / modelState.total)))
    : 0
  const modelStatusLabel =
    modelState.state === 'ready'
      ? t('Downloaded')
      : modelState.state === 'downloading'
        ? modelState.switching
          ? t('Switching mirror…')
          : (modelState.bytes ?? 0) <= 0
            ? t('Connecting to download source…')
            : t('Downloading the model · %lld%%', modelPct)
        : modelState.state === 'checking'
          ? t('Loading…')
          : modelState.state === 'waiting'
            ? t('Waiting for network')
            : modelState.state === 'failed'
              ? t('Download failed')
              : t('Not downloaded yet')
  const activeSourceLabel =
    modelState.source === 'hf-mirror'
      ? t('China Mirror (hf-mirror.com)')
      : modelState.source === 'huggingface'
        ? t('Hugging Face Official')
        : modelState.source === 'custom' || modelState.source === 'hf-endpoint'
          ? modelState.mirror || t('Custom Mirror URL')
          : ''

  const handleModelSourceChange = useCallback(
    async (next: ModelSource) => {
      setModelSource(next)
      if (next === 'custom') {
        const trimmed = customMirrorDraft.trim()
        if (!trimmed) return
        try {
          await appApi.setModelSource('custom', trimmed)
          setInfo((prev) => (prev ? { ...prev, modelSource: 'custom', modelMirrorUrl: trimmed } : prev))
        } catch (err) {
          toast.error(String(err))
        }
        return
      }
      try {
        await appApi.setModelSource(next, customMirrorDraft.trim())
        setInfo((prev) => (prev ? { ...prev, modelSource: next } : prev))
      } catch (err) {
        toast.error(String(err))
      }
    },
    [customMirrorDraft],
  )

  const handleApplyCustomMirror = useCallback(async () => {
    const trimmed = customMirrorDraft.trim()
    try {
      await appApi.setModelSource('custom', trimmed)
      setModelSource('custom')
      setInfo((prev) => (prev ? { ...prev, modelSource: 'custom', modelMirrorUrl: trimmed } : prev))
    } catch (err) {
      toast.error(String(err))
    }
  }, [customMirrorDraft])

  const handleImportModelFiles = useCallback(async () => {
    if (importingModel) return
    setImportingModel(true)
    try {
      const res = await appApi.importModelFiles()
      if (res.cancelled) return
      if (res.ready) {
        toast.success(t('Model imported and ready'))
        refresh()
      } else {
        toast.info(t('Partial model imported; downloading remaining file…', res.imported?.length ?? 1))
      }
    } catch (err) {
      toast.error(String(err))
    } finally {
      setImportingModel(false)
    }
  }, [importingModel, refresh, t])

  const handleCopyModelLinks = useCallback(async () => {
    try {
      const links = await appApi.modelDownloadLinks()
      await appApi.copyText(links.preferred)
      toast.success(t('Model links copied'))
    } catch (err) {
      toast.error(String(err))
    }
  }, [t])
  const modelBytes = info?.storage?.modelsBytes ?? 0
  const modelBadgeCls =
    modelState.state === 'ready'
      ? 'bg-emerald-500/12 text-emerald-700 dark:text-emerald-300'
      : modelState.state === 'downloading'
        ? 'bg-[#007aff]/12 text-[#007aff] dark:text-sky-300'
        : modelState.state === 'failed'
          ? 'bg-red-500/12 text-red-600 dark:text-red-400'
          : 'bg-current/8'

  const skipTypesDirtyRef = useRef(false)
  const skipTypesDraftRef = useRef(skipTypesDraft)
  skipTypesDraftRef.current = skipTypesDraft

  const applySkipTypes = useCallback(async () => {
    if (!skipTypesDirtyRef.current) return
    skipTypesDirtyRef.current = false
    try {
      const saved = await appApi.setSkipTypes(skipTypesDraftRef.current)
      setInfo((prev) => (prev ? { ...prev, skipTypes: saved } : prev))
      setSkipTypesDraft(saved.join(', '))
    } catch (err) {
      toast.error(String(err))
    }
  }, [])

  useEffect(() => {
    return () => {
      if (skipTypesDirtyRef.current) {
        applySkipTypes()
      }
    }
  }, [applySkipTypes, tab])

  return (
    <div className={`flex flex-col overflow-hidden ${embedded ? 'h-full' : 'h-screen'}`}>
      <div
        onMouseDown={(e) => {
          if (!embedded && e.button === 0 && canDragWindowHeaderFromTarget(e.target)) {
            appApi.startDragging().catch(() => {})
          }
        }}
        className={`flex min-h-9 shrink-0 items-center justify-between gap-3 px-3 pt-2.5 pb-2 ${
          !embedded && mac ? 'pl-[82px]' : ''
        }`}
      >
        {embedded ? (
          <button
            type="button"
            title="Esc"
            onClick={() => onClose?.()}
            className="inline-flex h-8 shrink-0 cursor-pointer items-center gap-1.5 rounded-full border border-black/[0.07] bg-white/55 px-3 text-xs font-medium text-neutral-800 shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] backdrop-blur-md transition-[background-color,transform] hover:bg-white/80 active:scale-[0.97] dark:border-white/[0.14] dark:bg-white/[0.09] dark:text-white/90 dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.16)] dark:hover:bg-white/[0.16]"
          >
            <ArrowLeft className="size-3.5" />
            <span>{t('Back to Search')}</span>
          </button>
        ) : (
          <div className="flex items-center gap-3">
            <img src="/findex-app-icon.png" alt="Findex" className="size-9 rounded-xl shadow-xs" />
            <h1 className="text-lg font-semibold tracking-tight">{t('Settings…').replace('…', '')}</h1>
          </div>
        )}

        <LiquidGlassTabs
          aria-label={t('General')}
          size="sm"
          appearance={appearance}
          resolvedTheme={resolvedTheme}
          className={tabsLook.trackClassName}
          highlightClassName={tabsLook.highlightClassName}
          value={tab}
          onValueChange={(next) => setTab(next)}
          options={[
            { value: 'general', label: t('General') },
            { value: 'folders', label: t('Folders') },
            { value: 'storage', label: t('Storage') },
          ]}
        />

        {embedded && (
          <button
            type="button"
            aria-label={t('Close')}
            title="Esc"
            onClick={() => onClose?.()}
            className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border border-black/[0.06] bg-white/45 text-neutral-700 transition-[background-color,transform] hover:bg-white/75 active:scale-[0.96] dark:border-white/[0.12] dark:bg-white/[0.08] dark:text-white/80 dark:hover:bg-white/[0.15]"
          >
            <X className="size-3.5" />
          </button>
        )}
      </div>

      <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto px-2 pt-0.5 pb-2.5">
        <div className="mx-auto w-full max-w-3xl space-y-3">
          {tab === 'general' && (
            <>
              {activeLicense && (
                <GlassCard
                  material={cardLook.material}
                  tint={cardLook.tint}
                  blur={cardLook.blur}
                  optics={cardLook.optics}
                  className={`glass-fallback-surface flex flex-wrap items-center justify-between gap-3 rounded-2xl p-4 ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <span
                      aria-hidden="true"
                      className={`grid size-8 shrink-0 place-items-center rounded-xl text-white shadow-xs ${
                        activeLicense.state === 'active'
                          ? 'bg-gradient-to-b from-emerald-400 to-emerald-600'
                          : activeLicense.state === 'trial'
                            ? 'bg-gradient-to-b from-[#38a0ff] to-[#007aff]'
                            : 'bg-gradient-to-b from-amber-400 to-amber-600'
                      }`}
                    >
                      {activeLicense.state === 'active' ? (
                        <BadgeCheck className="size-4" />
                      ) : activeLicense.state === 'trial' ? (
                        <Sparkles className="size-4" />
                      ) : (
                        <Lock className="size-4" />
                      )}
                    </span>
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2 text-sm font-semibold">
                        <span>{t('License')}</span>
                        {activeLicense.environment === 'test' && (
                          <span className="rounded-full bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-amber-800 dark:bg-amber-400/20 dark:text-amber-200">
                            {t('Test Mode')}
                          </span>
                        )}
                      </div>
                      <div className="truncate text-xs opacity-70 tabular-nums">
                        {activeLicense.state === 'active'
                          ? t('Unlocked · %lld / %lld', activeLicense.activationsUsed, activeLicense.activationsLimit)
                          : activeLicense.state === 'trial'
                            ? t('Trial active · %@', formatTrialRemaining(activeLicense.trialRemainingSecs, lang))
                            : t('3-day free trial ended')}
                      </div>
                    </div>
                  </div>
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={btnLook.className}
                    icon={<KeyRound className="size-3.5" />}
                    iconPosition="start"
                    onClick={() => {
                      if (onOpenLicense) onOpenLicense()
                      else setLicenseDialogOpen(true)
                    }}
                  >
                    {activeLicense.state === 'active' ? t('Manage License') : t('Activate License')}
                  </GlassButton>
                </GlassCard>
              )}

              <GlassCard
                material={cardLook.material}
                tint={cardLook.tint}
                blur={cardLook.blur}
                optics={cardLook.optics}
                className={`glass-fallback-surface space-y-4 rounded-2xl p-4 ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
              >
                <div className="flex items-center gap-2.5">
                  <span
                    aria-hidden="true"
                    className="grid size-7 place-items-center rounded-lg bg-gradient-to-b from-[#b45cff] to-[#7c3aed] text-white shadow-xs"
                  >
                    <SlidersHorizontal className="size-3.5" />
                  </span>
                  <span className="text-sm font-semibold">{t('Appearance')}</span>
                </div>

                <div
                  role="radiogroup"
                  aria-label={t('Appearance')}
                  className="mx-auto grid max-w-sm grid-cols-2 gap-x-6 gap-y-4 pt-0.5"
                >
                  {APPEARANCE_OPTIONS.map((opt) => {
                    const selected = appearance === opt.value
                    return (
                      <button
                        key={opt.value}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        data-appearance-option={opt.value}
                        onClick={() => {
                          onAppearanceChange(opt.value)
                          appApi
                            .setAppearance(opt.value)
                            .catch((err) => toast.error(String(err)))
                        }}
                        className="group flex cursor-pointer flex-col items-center gap-2 text-center outline-none"
                      >
                        <div
                          className={`relative aspect-[16/10] w-full overflow-hidden rounded-2xl transition-all duration-150 ${
                            selected
                              ? 'ring-[3px] ring-[#0a84ff] shadow-[0_6px_18px_rgba(10,132,255,0.28)]'
                              : 'ring-1 ring-black/10 group-hover:ring-black/25 dark:ring-white/15 dark:group-hover:ring-white/30'
                          }`}
                        >
                          {/* Abstract blue wave wallpaper matching macOS Appearance card */}
                          <div
                            aria-hidden="true"
                            className="absolute inset-0 bg-[radial-gradient(110%_95%_at_18%_22%,#2d7fff_0%,#1d4ed8_46%,#0c2470_100%)]"
                          />
                          <div
                            aria-hidden="true"
                            className="absolute -top-4 -left-4 h-20 w-24 rotate-[18deg] rounded-[28px] bg-gradient-to-br from-[#67b7ff]/80 via-[#2563eb]/65 to-transparent blur-[1px]"
                          />
                          <div
                            aria-hidden="true"
                            className="absolute -right-4 -bottom-5 h-20 w-28 -rotate-[16deg] rounded-[28px] bg-gradient-to-tl from-[#38bdf8]/55 via-[#4f46e5]/70 to-transparent"
                          />
                          <div className="relative flex h-full w-full items-center justify-center p-2.5">
                            <div className={`h-8 w-[76%] rounded-full ${opt.pillCls}`} />
                          </div>
                        </div>
                        <span
                          className={`text-xs transition-colors ${
                            selected
                              ? 'font-semibold text-[var(--findex-fg)]'
                              : 'font-medium text-[var(--findex-fg-muted)] group-hover:text-[var(--findex-fg)]'
                          }`}
                        >
                          {t(opt.labelKey)}
                        </span>
                      </button>
                    )
                  })}
                </div>

                <div className="grid gap-4 border-t border-current/10 pt-4 sm:grid-cols-2">
                  <GlassSelect
                    label={t('Language')}
                    className="!w-full"
                    value={language}
                    onValueChange={(next) => {
                      if (next === 'en' || next === 'zh-Hans') {
                        onLanguageChange(next)
                        appApi.setLanguage(next).catch((err) => toast.error(String(err)))
                      }
                    }}
                    options={[
                      { value: 'en', label: t('English') },
                      { value: 'zh-Hans', label: t('Chinese (Simplified)') },
                    ]}
                  />

                  <div className="flex flex-col gap-2">
                    <div className="text-sm font-medium">{t('Theme')}</div>
                    <LiquidGlassTabs
                      aria-label={t('Theme')}
                      size="md"
                      appearance={appearance}
                      resolvedTheme={resolvedTheme}
                      className={`!w-full *:flex-1 ${tabsLook.trackClassName}`}
                      highlightClassName={tabsLook.highlightClassName}
                      value={themeMode}
                      onValueChange={(next) => {
                        onThemeChange(next)
                        appApi.setTheme(next).catch((err) => toast.error(String(err)))
                      }}
                      options={[
                        { value: 'system', label: t('System') },
                        { value: 'light', label: t('Light') },
                        { value: 'dark', label: t('Dark') },
                      ]}
                    />
                  </div>
                </div>
              </GlassCard>

              <GlassCard
                material={cardLook.material}
                tint={cardLook.tint}
                blur={cardLook.blur}
                optics={cardLook.optics}
                className={`glass-fallback-surface space-y-4 rounded-2xl p-4 ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="text-sm font-semibold">{t('Search shortcut')}</div>
                    <div className="text-xs opacity-65">{t('Opens the search panel from any app.')}</div>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="inline-flex items-center gap-1 rounded-xl border border-black/10 bg-black/[0.04] px-3 py-1.5 font-mono text-xs font-semibold dark:border-white/15 dark:bg-white/10">
                      <KeyRound className="size-3.5 opacity-65" />
                      {recordingHotkey
                        ? t('Press the new shortcut…')
                        : info?.hotkey || t('none')}
                    </span>
                    {info?.shortcut?.method === 'grab' && !recordingHotkey && (
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        onClick={() => setRecordingHotkey(true)}
                      >
                        {t('Click to change')}
                      </GlassButton>
                    )}
                    {recordingHotkey && (
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        onClick={() => setRecordingHotkey(false)}
                      >
                        {t('Cancel')}
                      </GlassButton>
                    )}
                  </div>
                </div>
                {info?.shortcut?.command && info.shortcut.method === 'by_hand' && (
                  <code className="block rounded-xl bg-black/5 px-3 py-2 font-mono text-xs dark:bg-white/8">
                    {info.shortcut.command}
                  </code>
                )}

                <div className="flex flex-col gap-3 border-t border-current/10 pt-3 [&>*]:w-full [&>[data-theme]]:flex [&>[data-theme]]:justify-between">
                  {info?.canOpenAtLogin && (
                    <Switch
                      theme={resolvedTheme}
                      labelSide="left"
                      label={t('Open Findex when you log in')}
                      description={t('So the shortcut always works.')}
                      checked={Boolean(info.openAtLogin)}
                      onChange={(on) => {
                        setInfo((prev) => (prev ? { ...prev, openAtLogin: on } : prev))
                        appApi.setOpenAtLogin(on).catch((err) => {
                          setInfo((prev) => (prev ? { ...prev, openAtLogin: !on } : prev))
                          toast.error(String(err))
                        })
                      }}
                    />
                  )}

                  {info?.canChooseTrayClick && (
                    <GlassSelect
                      label={t('Tray icon click')}
                      className="!w-full"
                      value={info.trayClick || 'panel'}
                      onValueChange={(next) => {
                        if (!next) return
                        setInfo((prev) => (prev ? { ...prev, trayClick: next } : prev))
                        appApi.setTrayClick(next).catch((err) => toast.error(String(err)))
                      }}
                      options={[
                        { value: 'panel', label: t('Opens quick search panel') },
                        {
                          value: 'window',
                          label: isMacHost() ? t('Opens status menu') : t('Opens search menu'),
                        },
                      ]}
                    />
                  )}

                  {info?.code && (
                    <GlassSelect
                      label={t('Open code in')}
                      className="!w-full"
                      value={info.code.editor ?? 'default'}
                      onValueChange={(next) => {
                        if (!next) return
                        appApi
                          .setCodeEditor(next)
                          .then(() =>
                            setInfo((prev) =>
                              prev ? { ...prev, code: { ...prev.code, editor: next } } : prev,
                            ),
                          )
                          .catch((err) => toast.error(String(err)))
                      }}
                      options={[
                        ...(info.code.editors ?? []).map((e) => ({
                          value: e.id,
                          label: e.name,
                        })),
                        { value: 'default', label: t("The file's default app") },
                      ]}
                    />
                  )}

                  <div className="border-t border-current/10 pt-2">
                    <button
                      type="button"
                      aria-expanded={advancedExpanded}
                      onClick={() => setAdvancedExpanded((prev) => !prev)}
                      className="flex w-full cursor-pointer items-center gap-1.5 text-left text-xs font-medium opacity-75 transition-opacity hover:opacity-100"
                    >
                      <ChevronDown
                        className={`size-3.5 shrink-0 transition-transform duration-150 ${
                          advancedExpanded ? 'rotate-0' : '-rotate-90'
                        }`}
                      />
                      <span>{t('Advanced')}</span>
                    </button>
                    {advancedExpanded && (
                      <div className="mt-3 flex flex-col gap-3 [&>*]:w-full [&>[data-theme]]:flex [&>[data-theme]]:justify-between">
                        {info?.canCenter && (
                          <Switch
                            theme={resolvedTheme}
                            labelSide="left"
                            label={t('Center panel on screen')}
                            checked={Boolean(info.centered)}
                            onChange={(on) => {
                              setInfo((prev) => (prev ? { ...prev, centered: on } : prev))
                              appApi.setCenterPanel(on).catch((err) => toast.error(String(err)))
                            }}
                          />
                        )}
                        <Switch
                          theme={resolvedTheme}
                          labelSide="left"
                          label={t('Processor only (no GPU acceleration)')}
                          checked={Boolean(info?.processorOnly)}
                          onChange={(on) => {
                            setInfo((prev) => (prev ? { ...prev, processorOnly: on } : prev))
                            appApi.setProcessorOnly(on).catch((err) => toast.error(String(err)))
                          }}
                        />
                      </div>
                    )}
                  </div>
                </div>
              </GlassCard>

              <GlassCard
                material={cardLook.material}
                tint={cardLook.tint}
                blur={cardLook.blur}
                optics={cardLook.optics}
                className={`glass-fallback-surface space-y-3.5 rounded-2xl p-4 text-xs ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <button
                    type="button"
                    aria-expanded={aboutExpanded}
                    onClick={() => setAboutExpanded((prev) => !prev)}
                    className="flex min-w-0 flex-1 items-center gap-2 text-left transition-opacity hover:opacity-80"
                  >
                    <ChevronDown
                      className={`size-4 shrink-0 opacity-65 transition-transform duration-200 ${
                        aboutExpanded ? 'rotate-0' : '-rotate-90'
                      }`}
                    />
                    <span className="text-sm font-semibold">Findex {info?.version || ''}</span>
                    <span className="rounded-full bg-current/8 px-2 py-0.5 text-[10px] font-medium opacity-75">
                      {t('About & Changelog')}
                    </span>
                  </button>
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={`${btnLook.className}${
                      updateStatus?.updateAvailable ? ' ring-1 ring-[#007aff]/40' : ''
                    }`}
                    disabled={checkingUpdate}
                    icon={
                      updateStatus?.updateAvailable ? (
                        <Download className="size-3.5" />
                      ) : (
                        <RefreshCw
                          className={`size-3.5 ${checkingUpdate ? 'animate-spin' : ''}`}
                        />
                      )
                    }
                    iconPosition="start"
                    onClick={handleUpdateAction}
                  >
                    {checkingUpdate
                      ? t('Checking for updates…')
                      : t('Update %@', updateStatus?.latestVersion || info?.version || '')}
                  </GlassButton>
                </div>

                {aboutExpanded && (
                  <div className="space-y-1.5 border-t border-current/10 pt-3">
                    {updateStatus?.updateAvailable && updateStatus.latestVersion && (
                      <div className="mb-2 rounded-xl border border-[#007aff]/25 bg-[#007aff]/10 px-3 py-2 text-xs leading-relaxed text-[#0055b3] dark:border-[#38a0ff]/30 dark:bg-[#38a0ff]/15 dark:text-[#9ed0ff]">
                        {t(
                          mac
                            ? 'Findex %@ is available on findexmac.com. Download and drag to Applications to upgrade — your license, model, and index are kept automatically.'
                            : 'Findex %@ is available on findexmac.com/win. Download and run the installer to upgrade — your license, model, and index are kept automatically.',
                          updateStatus.latestVersion,
                        )}
                      </div>
                    )}
                    <div className="font-semibold opacity-90">{t('Changelog')}</div>
                    <ul className="space-y-1 pl-4 list-disc leading-relaxed opacity-75">
                      <li>
                        {t('Added multi-mirror model download with China mirror priority (hf-mirror.com), custom mirror URLs, and local .gguf import with SHA-256 verification.')}
                      </li>
                      <li>
                        {t('Unified DiskIndex instant filename & text search with Findex multimodal semantic search, evidence badges, and RRF ranking.')}
                      </li>
                      <li>
                        {t('Added Liquid Glass & frosted appearance themes, Simplified Chinese/English UI, draggable search panel, and dedicated code search.')}
                      </li>
                    </ul>
                  </div>
                )}
              </GlassCard>
            </>
          )}

          {tab === 'folders' && (
            <>
              <GlassCard
                material={cardLook.material}
                tint={cardLook.tint}
                blur={cardLook.blur}
                optics={cardLook.optics}
                className={`glass-fallback-surface space-y-3 rounded-2xl p-4 ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-sm font-semibold">
                      {state.searchable != null && state.files != null
                        ? t(
                            '%@ of %@ files searchable',
                            formatCount(state.searchable, lang),
                            formatCount(state.files, lang),
                          )
                        : state.line || t('Folders to search')}
                    </div>
                    {state.files != null && (
                      <div className="text-xs opacity-65">
                        {t(
                          '%@ of %@ indexed',
                          formatCount(state.searchable, lang),
                          formatCount(state.files, lang),
                        )}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={btnLook.className}
                      icon={<RefreshCw className="size-3.5" />}
                      iconPosition="start"
                      onClick={() => appApi.indexNow().catch((err) => toast.error(String(err)))}
                    >
                      {t('Index Now')}
                    </GlassButton>
                    {(info?.folders?.length ?? 0) > 0 && (
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        icon={state.paused ? <Play /> : <Pause />}
                        iconPosition="start"
                        onClick={() =>
                          appApi
                            .pauseIndexing(!state.paused)
                            .then(refresh)
                            .catch((err) => toast.error(String(err)))
                        }
                      >
                        {state.paused ? t('Resume') : t('Pause')}
                      </GlassButton>
                    )}
                  </div>
                </div>

                {state.progress != null && (
                  <div className="h-2 w-full overflow-hidden rounded-full bg-current/10">
                    <div
                      className="h-full rounded-full bg-[var(--findex-accent)] transition-[width] duration-300"
                      style={{ width: `${Math.round(100 * state.progress)}%` }}
                    />
                  </div>
                )}

                <div className="flex items-center justify-between pt-2">
                  <span className="text-sm font-semibold">{t('Folders to search')}</span>
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={btnLook.className}
                    icon={<FolderPlus />}
                    iconPosition="start"
                    onClick={() => {
                      if (onOpenFolderPicker) {
                        onOpenFolderPicker()
                      } else {
                        appApi.chooseFolders().catch((err) => toast.error(String(err)))
                      }
                    }}
                  >
                    {t('Add Folders…')}
                  </GlassButton>
                </div>

                {!info?.folders?.length ? (
                  <p className="text-xs opacity-65">
                    {t('No folders yet. Add the ones Findex should search.')}
                  </p>
                ) : (
                  <div className="space-y-2">
                    {info.folders.map((folder) => {
                      const summary = summaries.find((s) => samePath(s.path, folder))
                      const confirm = removingFolder && samePath(removingFolder, folder)
                      return (
                        <div
                          key={folder}
                          className="rounded-2xl border border-black/8 bg-black/[0.03] px-3.5 py-2.5 dark:border-white/10 dark:bg-white/[0.04]"
                        >
                          <div className="flex items-center justify-between gap-2">
                            <div className="min-w-0">
                              <div className="truncate text-sm font-medium">{basenameOf(folder)}</div>
                              <div className="truncate text-xs opacity-60">{folder}</div>
                            </div>
                            <div className="flex items-center gap-3">
                              {summary && (
                                <span className="text-xs opacity-70 tabular-nums">
                                  {t(
                                    '%@ of %@ indexed',
                                    formatCount(summary.indexed, lang),
                                    formatCount(summary.files, lang),
                                  )}
                                </span>
                              )}
                              <GlassButton
                                size="sm"
                                material={btnLook.material}
                                tint={btnLook.tint}
                                className={`!h-7 !px-2.5 ${btnLook.className}`}
                                aria-label={t('Remove')}
                                onClick={() => setRemovingFolder(folder)}
                              >
                                <Minus className="size-3.5" />
                              </GlassButton>
                            </div>
                          </div>

                          {confirm && (
                            <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-current/10 pt-2 text-xs">
                              <span>
                                {t(
                                  'Stop searching “%@”?',
                                  basenameOf(folder),
                                )}
                              </span>
                              <div className="flex items-center gap-2">
                                <GlassButton
                                  size="sm"
                                  material={btnLook.material}
                                  tint={btnLook.tint}
                                  className={btnLook.className}
                                  onClick={() => setRemovingFolder(null)}
                                >
                                  {t('Cancel')}
                                </GlassButton>
                                <GlassButton
                                  size="sm"
                                  material="tinted"
                                  className="bg-red-500 text-white"
                                  onClick={() => {
                                    setRemovingFolder(null)
                                    appApi
                                      .removeFolder(folder)
                                      .then(refresh)
                                      .catch((err) => toast.error(String(err)))
                                  }}
                                >
                                  {t('Remove')}
                                </GlassButton>
                              </div>
                            </div>
                          )}
                        </div>
                      )
                    })}
                  </div>
                )}
              </GlassCard>

              <GlassCard
                material={cardLook.material}
                tint={cardLook.tint}
                blur={cardLook.blur}
                optics={cardLook.optics}
                className={`glass-fallback-surface space-y-4 rounded-2xl p-4 ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
              >
                <div className="flex items-center justify-between">
                  <span className="text-sm font-semibold">{t('Skip these folders')}</span>
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={btnLook.className}
                    onClick={async () => {
                      const picked = await appApi.pickFolders()
                      if (picked.length && info) {
                        const next = [
                          ...info.skipped,
                          ...picked.filter((p) => !info.skipped.includes(p)),
                        ]
                        await appApi.setSkipped(next)
                        refresh()
                      }
                    }}
                  >
                    {t('Skip a Folder…')}
                  </GlassButton>
                </div>

                {info?.skipped?.length ? (
                  <div className="space-y-1.5">
                    {info.skipped.map((folder) => (
                      <div
                        key={folder}
                        className="flex items-center justify-between gap-2 rounded-xl bg-black/[0.03] px-3 py-1.5 text-xs dark:bg-white/[0.04]"
                      >
                        <span className="truncate">{folder}</span>
                        <button
                          type="button"
                          onClick={() =>
                            appApi
                              .setSkipped(info.skipped.filter((p) => p !== folder))
                              .then(refresh)
                          }
                          className="cursor-pointer text-blue-600 hover:underline dark:text-sky-300"
                        >
                          {t('Remove')}
                        </button>
                      </div>
                    ))}
                  </div>
                ) : (
                  <p className="text-xs opacity-60">
                    {t('Code, keys, certificates, hidden folders, app bundles and caches are always skipped.')}
                  </p>
                )}

                <div className="space-y-1.5">
                  <div className="text-xs font-medium">{t('Skip these file types')}</div>
                  <GlassInput
                    size="sm"
                    material={inputLook.material}
                    tint={inputLook.tint}
                    blur={inputLook.blur}
                    optics={inputLook.optics}
                    className={`!w-full [&_[data-glass-drop]]:!text-neutral-800 dark:[&_[data-glass-drop]]:!text-neutral-100 ${inputLook.className}`}
                    placeholder={t('e.g. heic, txt')}
                    value={skipTypesDraft}
                    clearLabel={t('Clear')}
                    onValueChange={(next) => {
                      skipTypesDirtyRef.current = true
                      setSkipTypesDraft(next)
                    }}
                    onBlur={applySkipTypes}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') applySkipTypes()
                    }}
                  />
                </div>

                <div className="space-y-2 border-t border-current/10 pt-3 [&>[data-theme]]:flex [&>[data-theme]]:w-full [&>[data-theme]]:justify-between">
                  <Switch
                    theme={resolvedTheme}
                    labelSide="left"
                    label={t('Index only at set hours')}
                    checked={Boolean(info?.indexHours?.on)}
                    onChange={(on) => {
                      const hours = info?.indexHours ?? { on: false, start: 60, end: 420 }
                      appApi
                        .setIndexHours(on, hours.start, hours.end)
                        .then(refresh)
                        .catch((err) => toast.error(String(err)))
                    }}
                  />
                  {info?.indexHours?.on && (
                    <div className="flex items-center gap-2 text-xs">
                      <span>{t('From')}</span>
                      <input
                        type="time"
                        value={formatClock(info.indexHours.start)}
                        onChange={(e) => {
                          const next = parseClock(e.target.value, info.indexHours.start)
                          appApi
                            .setIndexHours(true, next, info.indexHours.end)
                            .then(refresh)
                        }}
                        className="rounded-lg border border-black/15 bg-transparent px-2 py-1 dark:border-white/20"
                      />
                      <span>{t('To')}</span>
                      <input
                        type="time"
                        value={formatClock(info.indexHours.end)}
                        onChange={(e) => {
                          const next = parseClock(e.target.value, info.indexHours.end)
                          appApi
                            .setIndexHours(true, info.indexHours.start, next)
                            .then(refresh)
                        }}
                        className="rounded-lg border border-black/15 bg-transparent px-2 py-1 dark:border-white/20"
                      />
                    </div>
                  )}
                </div>
              </GlassCard>
            </>
          )}

          {tab === 'storage' && (
            <>
              <GlassCard
                material={cardLook.material}
                tint={cardLook.tint}
                blur={cardLook.blur}
                optics={cardLook.optics}
                className={`glass-fallback-surface space-y-3 rounded-2xl p-4 text-xs ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-sm font-semibold">{t('Model')}</span>
                  <div className="flex items-center gap-2">
                    {modelState.state === 'ready' && modelBytes > 0 && (
                      <span className="font-medium tabular-nums" data-model-size="">
                        {formatBytes(modelBytes, lang)}
                      </span>
                    )}
                    <span
                      data-model-status=""
                      className={`rounded-full px-2.5 py-0.5 font-medium ${modelBadgeCls}`}
                    >
                      {modelStatusLabel}
                    </span>
                  </div>
                </div>

                {modelState.state === 'downloading' && (
                  <div className="space-y-1.5">
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-black/[0.08] dark:bg-white/[0.12]">
                      <div
                        className="h-full rounded-full bg-[#007aff] transition-[width] duration-200"
                        style={{ width: `${modelPct}%` }}
                      />
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] opacity-70">
                      <span className="tabular-nums">
                        {modelState.bytes != null && (modelState.total ?? 0) > 0
                          ? `${formatBytes(modelState.bytes, lang)} / ${formatBytes(modelState.total, lang)}`
                          : ''}
                      </span>
                      {activeSourceLabel && <span>{t('Current source: %@', activeSourceLabel)}</span>}
                    </div>
                    {modelState.problem && (
                      <div className="text-[11px] text-amber-600 dark:text-amber-400">
                        {modelState.problem}
                      </div>
                    )}
                  </div>
                )}

                <div className="space-y-2 border-t border-current/10 pt-3">
                  <GlassSelect
                    label={t('Download source')}
                    className="!w-full"
                    value={modelSource}
                    onValueChange={(next) => {
                      if (
                        next === 'auto' ||
                        next === 'hf-mirror' ||
                        next === 'huggingface' ||
                        next === 'custom'
                      ) {
                        handleModelSourceChange(next)
                      }
                    }}
                    options={[
                      { value: 'auto', label: t('Auto (Recommended)') },
                      { value: 'hf-mirror', label: t('China Mirror (hf-mirror.com)') },
                      { value: 'huggingface', label: t('Hugging Face Official') },
                      { value: 'custom', label: t('Custom Mirror URL') },
                    ]}
                  />
                  {modelSource === 'custom' && (
                    <div className="flex items-center gap-2">
                      <GlassInput
                        size="sm"
                        material={inputLook.material}
                        tint={inputLook.tint}
                        blur={inputLook.blur}
                        optics={inputLook.optics}
                        className={`!w-full flex-1 [&_[data-glass-drop]]:!text-neutral-800 dark:[&_[data-glass-drop]]:!text-neutral-100 ${inputLook.className}`}
                        placeholder={t('Custom mirror placeholder')}
                        value={customMirrorDraft}
                        clearLabel={t('Clear')}
                        onValueChange={setCustomMirrorDraft}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') handleApplyCustomMirror()
                        }}
                      />
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        onClick={handleApplyCustomMirror}
                      >
                        {t('Apply')}
                      </GlassButton>
                    </div>
                  )}
                  <p className="text-[11px] leading-relaxed opacity-65">
                    {t('Auto mode picks the best mirror for your region and falls back automatically if blocked.')}
                  </p>
                </div>

                {modelState.state !== 'ready' && (
                  <div className="space-y-2 rounded-2xl bg-current/[0.045] px-3 py-2.5">
                    <div className="text-[11px] leading-relaxed opacity-75">
                      {modelState.state === 'failed' && modelState.message
                        ? modelState.message
                        : t('If direct download is slow or blocked, copy the mirror links to download manually and click Import Local Model… (SHA-256 verified).')}
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                      {modelState.state !== 'downloading' && modelState.state !== 'checking' && (
                        <GlassButton
                          size="sm"
                          material={btnLook.material}
                          tint={btnLook.tint}
                          className={btnLook.className}
                          icon={modelState.state === 'failed' ? <RefreshCw /> : <Download />}
                          iconPosition="start"
                          onClick={() =>
                            appApi.downloadModel().catch((err) => toast.error(String(err)))
                          }
                        >
                          {modelState.state === 'failed' ? t('Retry') : t('Download Model')}
                        </GlassButton>
                      )}
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        icon={<FolderOpen />}
                        iconPosition="start"
                        disabled={importingModel}
                        onClick={handleImportModelFiles}
                      >
                        {t('Import Local Model…')}
                      </GlassButton>
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        icon={<Copy />}
                        iconPosition="start"
                        onClick={handleCopyModelLinks}
                      >
                        {t('Copy Mirror Links')}
                      </GlassButton>
                    </div>
                  </div>
                )}

                {info?.storage?.models && (
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate opacity-70">{info.storage.models}</span>
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={btnLook.className}
                      onClick={() =>
                        appApi.revealPath(info.storage.models!).catch((err) => toast.error(String(err)))
                      }
                    >
                      {t(mac ? 'Show in Finder' : 'Show in Explorer')}
                    </GlassButton>
                  </div>
                )}

                <div className="border-t border-current/10 pt-3 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-sm font-semibold">{t('Semantic Index')}</span>
                    <span className="font-medium tabular-nums">
                      {formatBytes(info?.storage?.indexBytes ?? 0, lang)}
                      {info?.storage?.codeBytes
                        ? ` · ${t('Code index')}: ${formatBytes(info.storage.codeBytes, lang)}`
                        : ''}
                    </span>
                  </div>
                  {info?.storage?.index && (
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate opacity-70">{info.storage.index}</span>
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        onClick={() =>
                          appApi.revealPath(info.storage.index!).catch((err) => toast.error(String(err)))
                        }
                      >
                        {t(mac ? 'Show in Finder' : 'Show in Explorer')}
                      </GlassButton>
                    </div>
                  )}
                </div>

                {info?.storage?.diskIndex && (
                  <div className="border-t border-current/10 pt-3 space-y-2">
                    <div className="flex items-center justify-between">
                      <span className="text-sm font-semibold">{t('Whole-Disk Index')}</span>
                      <span className="font-medium tabular-nums">
                        {formatBytes(info.storage.diskIndexBytes ?? 0, lang)}
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate opacity-70">{info.storage.diskIndex}</span>
                      <GlassButton
                        size="sm"
                        material={btnLook.material}
                        tint={btnLook.tint}
                        className={btnLook.className}
                        onClick={() =>
                          appApi.revealPath(info.storage.diskIndex!).catch((err) => toast.error(String(err)))
                        }
                      >
                        {t(mac ? 'Show in Finder' : 'Show in Explorer')}
                      </GlassButton>
                    </div>
                  </div>
                )}
              </GlassCard>

              <GlassCard
                material={cardLook.material}
                tint={cardLook.tint}
                blur={cardLook.blur}
                optics={cardLook.optics}
                className={`glass-fallback-surface space-y-2.5 rounded-2xl p-4 text-xs ${SETTINGS_CARD_SHADOW} ${cardLook.className}`}
              >
                <div className="flex items-center gap-2 text-sm font-semibold">
                  <Shield className="size-4" />
                  <span>{t('Privacy')}</span>
                </div>
                <p className="leading-relaxed opacity-75">
                  {t(mac ? 'Findex reads the folders you choose and keeps what it learns in its index, on this Mac. It goes online only to download its model, once, and to check for updates (General), which sends nothing about your files.' : 'Findex reads the folders you choose and keeps what it learns in its index, on this PC. It goes online only to download its model, once, and to check for updates (General), which sends nothing about your files.')}
                </p>
              </GlassCard>
            </>
          )}
        </div>
      </div>
      {!onOpenLicense && (
        <LicenseDialog
          open={licenseDialogOpen}
          dismissible={activeLicense?.state !== 'expired'}
          status={activeLicense}
          appearance={appearance}
          onClose={() => setLicenseDialogOpen(false)}
          onStatusChange={setLocalLicense}
        />
      )}
    </div>
  )
}
