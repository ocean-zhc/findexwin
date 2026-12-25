import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from '@ui-sdk/react/popover'
import {
  ChevronDown,
  Database,
  FolderOpen,
  Pause,
  Play,
  RefreshCw,
  RotateCw,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Terminal,
} from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import { GlassLayer } from '@/components/liquid-glass/glass-layer'
import { useI18n } from '@/i18n'
import { formatBytes, formatCount } from '@/lib/format'
import { appApi, isMacHost } from '@/lib/tauri'
import {
  glassButtonPropsFor,
  glassPopoverCardPropsFor,
  glassPopoverTriggerPropsFor,
  schedulePopoverGlassSync,
  type ResolvedTheme,
} from '@/lib/theme'
import type { AppearanceStyle, AppRuntimeState, DiskIndexStatusDto } from '@/lib/types'

interface IndexStatusPopoverProps {
  status: DiskIndexStatusDto
  appState?: AppRuntimeState
  hasFolders?: boolean
  resolvedTheme: ResolvedTheme
  appearance: AppearanceStyle
  onRefreshStatus: () => void
  onRestartDiskIndex: () => void
  onOpenSettingsTab?: (tab: 'folders' | 'storage') => void
  onTogglePause?: () => void
}

export function IndexStatusPopover({
  status,
  appState,
  hasFolders = false,
  resolvedTheme,
  appearance,
  onRefreshStatus,
  onRestartDiskIndex,
  onOpenSettingsTab,
  onTogglePause,
}: IndexStatusPopoverProps) {
  const { lang, t } = useI18n()
  const [open, setOpen] = useState(false)
  const [diagExpanded, setDiagExpanded] = useState(false)
  const contentRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) return
    return schedulePopoverGlassSync(() => contentRef.current)
  }, [diagExpanded, open, appearance, resolvedTheme])
  const mac = isMacHost()
  const triggerLook = glassPopoverTriggerPropsFor(appearance, resolvedTheme)
  const panelLook = glassPopoverCardPropsFor(appearance, resolvedTheme)
  const btnLook = glassButtonPropsFor(appearance, resolvedTheme)

  const summary =
    status.entries != null && status.contentDocs != null
      ? t(
          '%@ names · %@ text files',
          formatCount(status.entries, lang),
          formatCount(status.contentDocs, lang),
        )
      : status.statusError || t('Index Status')

  const model = appState?.model
  const modelPct =
    model?.state === 'downloading' && (model.total ?? 0) > 0
      ? Math.max(0, Math.min(100, Math.floor(((model.bytes ?? 0) / Math.max(1, model.total ?? 1)) * 100)))
      : null
  const indexPct =
    typeof appState?.progress === 'number'
      ? Math.max(0, Math.min(100, Math.round(appState.progress * 100)))
      : null
  const needsPermission = mac && status.fullDiskAccess === false
  const modelFailed = model?.state === 'failed'
  const isBusy =
    model?.state === 'downloading' ||
    appState?.activity === 'indexing' ||
    appState?.activity === 'syncing' ||
    appState?.activity === 'finishing'

  const dotCls =
    modelFailed || needsPermission
      ? 'bg-amber-500'
      : isBusy
        ? 'bg-[#007aff] animate-pulse'
        : appState?.paused
          ? 'bg-amber-400'
          : 'bg-emerald-500'

  const pillLabel = needsPermission
    ? t('Permission needed')
    : modelFailed
      ? t('Model issue')
      : modelPct != null
        ? t('Model · %lld%%', modelPct)
        : indexPct != null
          ? t('Indexing · %lld%%', indexPct)
          : appState?.paused
            ? t('Paused')
            : t('Ready')

  return (
    <Popover
      open={open}
      onOpenChange={setOpen}
      container={typeof document !== 'undefined' ? document.body : undefined}
    >
      <PopoverTrigger
        render={
          <button
            type="button"
            data-glass-host=""
            aria-label={t('Index Status')}
            className={`inline-flex h-8 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-full px-3 text-[11px] font-medium whitespace-nowrap outline-none select-none transition-transform duration-150 hover:scale-[1.02] active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[#3291FF] focus-visible:ring-offset-2 ${triggerLook.className}`}
          />
        }
      >
        <GlassLayer
          material={triggerLook.material}
          tint={triggerLook.tint}
          blur={triggerLook.blur}
          optics={triggerLook.optics}
          swell={false}
        />
        <span className={`size-2 shrink-0 rounded-full ${dotCls}`} aria-hidden="true" />
        <span>{pillLabel}</span>
      </PopoverTrigger>

      <PopoverContent
        data-findex-popover=""
        side="top"
        align="end"
        sideOffset={8}
        render={
          <GlassCard
            material={panelLook.material}
            tint={panelLook.tint}
            blur={panelLook.blur}
            optics={panelLook.optics}
            className={`group/glass z-50 flex !w-[min(23rem,calc(100vw-2rem))] flex-col gap-3 rounded-[26px] p-4 text-[15px] text-neutral-900 outline-none overflow-visible! origin-(--transform-origin) transition-[opacity,scale] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] data-[ending-style]:duration-100 data-[ending-style]:scale-[0.97] data-[ending-style]:opacity-0 data-[starting-style]:scale-[0.97] data-[starting-style]:opacity-0 motion-reduce:scale-100! dark:text-white data-[glass-tone=dark]:text-white data-[glass-tone=light]:text-neutral-900 ${panelLook.className}`}
          />
        }
      >
        <div ref={contentRef} className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-2">
            <PopoverTitle className="text-sm font-semibold tracking-tight">
              {t('Search Readiness')}
            </PopoverTitle>
            <GlassButton
              size="sm"
              material={btnLook.material}
              tint={btnLook.tint}
              className={`!h-7 !px-2.5 !text-xs ${btnLook.className}`}
              icon={<RefreshCw className={`size-3 ${status.checkingStatus ? 'animate-spin' : ''}`} />}
              iconPosition="start"
              onClick={onRefreshStatus}
            >
              {t('Refresh Status')}
            </GlassButton>
          </div>

          <div className="space-y-2.5 text-xs">
            {/* Instant Disk Search section */}
            <div className="rounded-2xl bg-current/[0.06] px-3 py-2.5 space-y-1.5">
              <div className="flex items-center gap-1.5 font-semibold">
                <Database className="size-3.5 opacity-75" />
                <span>{t('Instant Disk Search')}</span>
              </div>
              <div className="opacity-85">{summary}</div>
              <div className="flex flex-wrap gap-x-3 gap-y-1 text-[11px] opacity-70">
                {status.indexBytes != null && (
                  <span>
                    {t('Index size')}: {formatBytes(status.indexBytes + (status.contentBytes ?? 0), lang)}
                  </span>
                )}
                {status.contentPending != null && status.contentPending > 0 && (
                  <span>{t(' · %@ pending', formatCount(status.contentPending, lang))}</span>
                )}
              </div>
              {mac && status.fullDiskAccess !== null && (
                <div className="space-y-1 pt-0.5 text-[11px]">
                  <div className="flex items-center gap-1.5">
                    {status.fullDiskAccess ? (
                      <>
                        <ShieldCheck className="size-3.5 text-emerald-500" />
                        <span>
                          {t('Full Disk Access')}: {t('Available')}
                        </span>
                      </>
                    ) : (
                      <>
                        <ShieldAlert className="size-3.5 text-amber-500" />
                        <span>
                          {t('Full Disk Access')}: {t('Not granted')}
                        </span>
                      </>
                    )}
                  </div>
                  {!status.fullDiskAccess && (
                    <p className="text-[11px] leading-relaxed opacity-75">
                      {status.appFullDiskAccess
                        ? t(
                            'Findex already has Full Disk Access, but the running DiskIndex service does not. Restart DiskIndex Service to apply it.',
                          )
                        : t(
                            'Grant Full Disk Access to Findex in Privacy Settings, then quit and reopen Findex (or restart DiskIndex Service if you granted the helper directly).',
                          )}
                    </p>
                  )}
                </div>
              )}
              {status.statusError && (
                <div className="rounded-xl bg-amber-500/15 px-2.5 py-1.5 text-[11px] text-amber-700 dark:text-amber-300">
                  {status.statusError}
                </div>
              )}
              {mac && status.fullDiskAccess === false && (
                <div className="flex flex-wrap gap-1.5 pt-1">
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={`!h-7 !px-2.5 !text-[11px] ${btnLook.className}`}
                    icon={<ShieldAlert className="size-3" />}
                    iconPosition="start"
                    onClick={() => appApi.openPrivacySettings().catch(() => {})}
                  >
                    {t('Open Privacy Settings…')}
                  </GlassButton>
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={`!h-7 !px-2.5 !text-[11px] ${btnLook.className}`}
                    disabled={status.checkingStatus}
                    icon={<RotateCw className={`size-3 ${status.checkingStatus ? 'animate-spin' : ''}`} />}
                    iconPosition="start"
                    onClick={onRestartDiskIndex}
                  >
                    {t('Restart DiskIndex Service')}
                  </GlassButton>
                </div>
              )}
            </div>

            {/* AI Semantic Search section */}
            <div className="rounded-2xl bg-current/[0.06] px-3 py-2.5 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 font-semibold">
                  <Sparkles className="size-3.5 opacity-75" />
                  <span>{t('AI Semantic Search')}</span>
                </div>
                <span
                  className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${
                    model?.state === 'ready'
                      ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                      : model?.state === 'failed'
                        ? 'bg-red-500/15 text-red-600 dark:text-red-300'
                        : model?.state === 'downloading'
                          ? 'bg-[#007aff]/14 text-[#0066e0] dark:text-sky-300'
                          : 'bg-current/10'
                  }`}
                >
                  {model?.state === 'ready'
                    ? t('Ready')
                    : model?.state === 'downloading'
                      ? t('Downloading the model · %lld%%', modelPct ?? 0)
                      : model?.state === 'failed'
                        ? t('Download failed')
                        : model?.state === 'waiting'
                          ? t('Waiting for network')
                          : t('Loading…')}
                </span>
              </div>

              {modelPct != null && (
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-black/[0.09] dark:bg-white/[0.14]">
                  <div
                    className="h-full rounded-full bg-[#007aff] transition-[width] duration-200"
                    style={{ width: `${modelPct}%` }}
                  />
                </div>
              )}

              <div className="text-[11px] opacity-80">
                {appState?.line ||
                  (hasFolders ? t('Indexing') : t('No folders yet. Add the ones Findex should search.'))}
              </div>

              {indexPct != null && (
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-black/[0.09] dark:bg-white/[0.14]">
                  <div
                    className="h-full rounded-full bg-emerald-500 transition-[width] duration-200"
                    style={{ width: `${indexPct}%` }}
                  />
                </div>
              )}

              <div className="flex flex-wrap gap-1.5 pt-0.5">
                {hasFolders && onTogglePause && (
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={`!h-7 !px-2.5 !text-[11px] ${btnLook.className}`}
                    icon={appState?.paused ? <Play className="size-3" /> : <Pause className="size-3" />}
                    iconPosition="start"
                    onClick={onTogglePause}
                  >
                    {appState?.paused ? t('Resume') : t('Pause')}
                  </GlassButton>
                )}
                {onOpenSettingsTab && (
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={`!h-7 !px-2.5 !text-[11px] ${btnLook.className}`}
                    icon={modelFailed ? <Settings className="size-3" /> : <FolderOpen className="size-3" />}
                    iconPosition="start"
                    onClick={() => {
                      setOpen(false)
                      onOpenSettingsTab(modelFailed ? 'storage' : 'folders')
                    }}
                  >
                    {modelFailed ? t('Open Storage Settings') : t('Manage Folders…')}
                  </GlassButton>
                )}
              </div>
            </div>

            {/* Collapsible Advanced Diagnostics */}
            <div className="pt-0.5">
              <button
                type="button"
                aria-expanded={diagExpanded}
                onClick={() => setDiagExpanded((prev) => !prev)}
                className="flex w-full cursor-pointer items-center gap-1.5 text-left text-[11px] font-medium opacity-70 hover:opacity-100"
              >
                <ChevronDown
                  className={`size-3 shrink-0 transition-transform duration-150 ${
                    diagExpanded ? 'rotate-0' : '-rotate-90'
                  }`}
                />
                <span>{t('Advanced Diagnostics')}</span>
              </button>
              {diagExpanded && (
                <div className="mt-2 space-y-2">
                  <p className="text-[11px] leading-relaxed opacity-70">
                    {t('The index is shared with the DiskIndex CLI. Closing this window leaves its daemon running. Content exclusions are in content-skip.txt in the index folder.')}
                  </p>
                  <div className="flex flex-col gap-1.5">
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={`!h-8 justify-start !px-3 !text-xs ${btnLook.className}`}
                      icon={<Terminal className="size-3.5" />}
                      iconPosition="start"
                      onClick={() => appApi.showDiskIndexHelper().catch(() => {})}
                    >
                      {t('Show DiskIndex Helper')}
                    </GlassButton>
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={`!h-8 justify-start !px-3 !text-xs ${btnLook.className}`}
                      icon={<FolderOpen className="size-3.5" />}
                      iconPosition="start"
                      onClick={() => appApi.showDiskIndexFolder().catch(() => {})}
                    >
                      {t('Show DiskIndex Index Folder')}
                    </GlassButton>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      </PopoverContent>
    </Popover>
  )
}
