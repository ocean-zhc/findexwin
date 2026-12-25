import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from '@ui-sdk/react/popover'
import {
  FileSearch,
  Folder,
  HelpCircle,
  RotateCcw,
  SlidersHorizontal,
  X,
} from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { RangeSlider } from '@/components/liquid-glass/controls/RangeSlider'
import { Switch } from '@/components/liquid-glass/controls/Switch'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import { GlassInput } from '@/components/liquid-glass/glass-input'
import { GlassLayer } from '@/components/liquid-glass/glass-layer'
import { GlassSelect } from '@/components/liquid-glass/glass-select'
import { LiquidGlassTabs } from '@/components/LiquidGlassTabs'
import { useI18n } from '@/i18n'
import { basenameOf } from '@/lib/format'
import { appApi } from '@/lib/tauri'
import {
  glassButtonPropsFor,
  glassPopoverCardPropsFor,
  glassPopoverTriggerPropsFor,
  glassTabsClassFor,
  isFrostedAppearance,
  schedulePopoverGlassSync,
  searchInputPropsFor,
  type ResolvedTheme,
} from '@/lib/theme'
import {
  DEFAULT_FILTERS,
  type AppearanceStyle,
  type DiskIndexFilters,
  type SearchMode,
} from '@/lib/types'

interface SearchOptionsPopoverProps {
  mode: SearchMode
  filters: DiskIndexFilters
  resolvedTheme: ResolvedTheme
  appearance: AppearanceStyle
  onModeChange: (mode: SearchMode) => void
  onFiltersChange: (filters: DiskIndexFilters) => void
  onOpenSyntax: () => void
}

const MODES: SearchMode[] = [
  'automatic',
  'meaning',
  'names',
  'content',
  'regex',
  'symbols',
  'query',
  'recent',
]

const ALL_SENTINEL = '__all__'

const COMPACT_SELECT_CLS =
  '!w-full !gap-1 [&>:first-child]:!text-[11px] [&>:first-child]:!font-medium [&>:first-child]:!opacity-75 [&>button]:!h-9 [&>button]:!pl-3.5 [&>button]:!pr-2.5 [&>button]:!text-xs'

export function countActiveFilters(mode: SearchMode, filters: DiskIndexFilters): number {
  let count = mode !== 'automatic' ? 1 : 0
  if (filters.scope) count += 1
  if (filters.ext) count += 1
  if (filters.type) count += 1
  if (filters.size) count += 1
  if (filters.mtime) count += 1
  if (filters.git) count += 1
  if (filters.caseMode !== 'smart') count += 1
  if (filters.context !== DEFAULT_FILTERS.context) count += 1
  if (!filters.boost) count += 1
  if (filters.near) count += 1
  if (filters.hideIgnored) count += 1
  return count
}

export function SearchOptionsPopover({
  mode,
  filters,
  resolvedTheme,
  appearance,
  onModeChange,
  onFiltersChange,
  onOpenSyntax,
}: SearchOptionsPopoverProps) {
  const { lang, t } = useI18n()
  const [open, setOpen] = useState(false)
  const contentRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) return
    return schedulePopoverGlassSync(() => contentRef.current)
  }, [open, appearance, resolvedTheme])
  const activeCount = countActiveFilters(mode, filters)
  const frosted = isFrostedAppearance(appearance)
  const triggerLook = glassPopoverTriggerPropsFor(appearance, resolvedTheme)
  const panelLook = glassPopoverCardPropsFor(appearance, resolvedTheme)
  const btnLook = glassButtonPropsFor(appearance, resolvedTheme)
  const inputLook = searchInputPropsFor(appearance, resolvedTheme)
  const tabsLook = glassTabsClassFor(appearance)

  const modeLabel: Record<SearchMode, string> = {
    automatic: t('Automatic'),
    meaning: t('Meaning'),
    names: t('Names'),
    content: t('Content'),
    regex: t('Regex'),
    symbols: t('Symbols'),
    query: t('Query'),
    recent: t('Recent'),
  }

  const buttonLabel =
    activeCount > 0 ? `${t('Filters')} (${activeCount})` : t('Filters')

  const update = (patch: Partial<DiskIndexFilters>) => {
    onFiltersChange({ ...filters, ...patch })
  }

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
            aria-label={t('Search Options')}
            className={`inline-flex h-9 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-full px-3.5 text-xs font-medium whitespace-nowrap outline-none select-none transition-transform duration-150 hover:scale-[1.02] active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[#3291FF] focus-visible:ring-offset-2 ${triggerLook.className}`}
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
        <SlidersHorizontal className="size-3.5 shrink-0" />
        <span>{buttonLabel}</span>
      </PopoverTrigger>

      <PopoverContent
        data-findex-popover=""
        side="bottom"
        align="end"
        sideOffset={8}
        render={
          <GlassCard
            material={panelLook.material}
            tint={panelLook.tint}
            blur={panelLook.blur}
            optics={panelLook.optics}
            className={`group/glass z-50 flex !w-[min(27.5rem,calc(100vw-2rem))] flex-col gap-3 rounded-[26px] p-4 text-[15px] text-neutral-900 outline-none overflow-visible! origin-(--transform-origin) transition-[opacity,scale] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] data-[ending-style]:duration-100 data-[ending-style]:scale-[0.97] data-[ending-style]:opacity-0 data-[starting-style]:scale-[0.97] data-[starting-style]:opacity-0 motion-reduce:scale-100! dark:text-white data-[glass-tone=dark]:text-white data-[glass-tone=light]:text-neutral-900 ${panelLook.className}`}
          />
        }
      >
        <div ref={contentRef} className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-2">
            <PopoverTitle className="text-sm font-semibold tracking-tight">
              {t('Search Options')}
            </PopoverTitle>
            <div className="flex items-center gap-1.5">
              <GlassButton
                size="sm"
                material={btnLook.material}
                tint={btnLook.tint}
                className={`!h-7 !px-2.5 !text-[11px] ${btnLook.className}`}
                icon={<HelpCircle className="size-3.5" />}
                iconPosition="start"
                onClick={() => {
                  setOpen(false)
                  onOpenSyntax()
                }}
              >
                {t('Query syntax…')}
              </GlassButton>
              {activeCount > 0 && (
                <GlassButton
                  size="sm"
                  material={btnLook.material}
                  tint={btnLook.tint}
                  className={`!h-7 !px-2.5 !text-[11px] ${btnLook.className}`}
                  icon={<RotateCcw className="size-3" />}
                  iconPosition="start"
                  onClick={() => {
                    onModeChange('automatic')
                    onFiltersChange({ ...DEFAULT_FILTERS })
                  }}
                >
                  {t('Reset')}
                </GlassButton>
              )}
            </div>
          </div>

          <div className="-mx-1.5 max-h-[68vh] space-y-3 overflow-x-hidden overflow-y-auto px-2.5 py-1.5 text-xs">
            <GlassSelect
              tempo="quick"
              label={t('Automatic')}
              className={COMPACT_SELECT_CLS}
              value={mode}
              onValueChange={(next) => {
                if (next) onModeChange(next as SearchMode)
              }}
              options={MODES.map((m) => ({ value: m, label: modeLabel[m] }))}
            />

            <p className="text-[11px] leading-relaxed opacity-75">
              {mode === 'automatic'
                ? t('Automatic combines meaning, file names and text. Choose another search only when you need its specific syntax.')
                : t('Names forgive typos. Query mode accepts all DiskIndex filters and combines them in one search.')}
            </p>

            {/* Search folder & Near file pickers */}
            <div className="grid grid-cols-2 gap-2.5">
              <div className="space-y-1">
                <div className="text-[11px] font-medium opacity-75">{t('Search folder')}</div>
                <div className="flex items-center gap-1.5">
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={`!h-9 min-w-0 flex-1 !justify-start !px-3 !text-xs ${btnLook.className}`}
                    icon={<Folder className="size-3.5 shrink-0 opacity-75" />}
                    iconPosition="start"
                    onClick={async () => {
                      const folder = await appApi.pickScopeFolder()
                      if (folder) update({ scope: folder })
                    }}
                  >
                    <span className="truncate">
                      {filters.scope ? basenameOf(filters.scope) : t('All accessible disks')}
                    </span>
                  </GlassButton>
                  {filters.scope && (
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={`!size-8 shrink-0 !px-0 ${btnLook.className}`}
                      aria-label={t('Clear')}
                      onClick={() => update({ scope: '' })}
                    >
                      <X className="size-3.5" />
                    </GlassButton>
                  )}
                </div>
              </div>

              <div className="space-y-1">
                <div className="text-[11px] font-medium opacity-75">{t('Prefer Nearby Files')}</div>
                <div className="flex items-center gap-1.5">
                  <GlassButton
                    size="sm"
                    material={btnLook.material}
                    tint={btnLook.tint}
                    className={`!h-9 min-w-0 flex-1 !justify-start !px-3 !text-xs ${btnLook.className}`}
                    icon={<FileSearch className="size-3.5 shrink-0 opacity-75" />}
                    iconPosition="start"
                    onClick={async () => {
                      const file = await appApi.pickNearFile()
                      if (file) update({ near: file })
                    }}
                  >
                    <span className="truncate">
                      {filters.near ? basenameOf(filters.near) : t('Near a File…')}
                    </span>
                  </GlassButton>
                  {filters.near && (
                    <GlassButton
                      size="sm"
                      material={btnLook.material}
                      tint={btnLook.tint}
                      className={`!size-8 shrink-0 !px-0 ${btnLook.className}`}
                      aria-label={t('Clear')}
                      onClick={() => update({ near: '' })}
                    >
                      <X className="size-3.5" />
                    </GlassButton>
                  )}
                </div>
              </div>
            </div>

            {/* Valid DiskIndex filter selects */}
            <div className="grid grid-cols-2 gap-2.5">
              <GlassSelect
                tempo="quick"
                label={t('More file types')}
                className={COMPACT_SELECT_CLS}
                value={filters.type || ALL_SENTINEL}
                onValueChange={(type) =>
                  update({ type: !type || type === ALL_SENTINEL ? '' : type })
                }
                options={[
                  { value: ALL_SENTINEL, label: t('All') },
                  { value: 'image', label: t('Images') },
                  { value: 'doc', label: t('Documents') },
                  { value: 'code', label: t('Code') },
                  { value: 'video', label: t('Video') },
                  { value: 'audio', label: t('Audio') },
                  { value: 'archive', label: t('Archive') },
                  { value: 'font', label: t('Font') },
                ]}
              />

              <GlassSelect
                tempo="quick"
                label={t('Size')}
                className={COMPACT_SELECT_CLS}
                value={filters.size || ALL_SENTINEL}
                onValueChange={(size) =>
                  update({ size: !size || size === ALL_SENTINEL ? '' : size })
                }
                options={[
                  { value: ALL_SENTINEL, label: t('All') },
                  { value: '<1mb', label: '< 1 MB' },
                  { value: '>1mb', label: '> 1 MB' },
                  { value: '>10mb', label: '> 10 MB' },
                  { value: '>100mb', label: '> 100 MB' },
                ]}
              />

              <GlassSelect
                tempo="quick"
                label={t('Modified')}
                className={COMPACT_SELECT_CLS}
                value={filters.mtime || ALL_SENTINEL}
                onValueChange={(mtime) =>
                  update({ mtime: !mtime || mtime === ALL_SENTINEL ? '' : mtime })
                }
                options={[
                  { value: ALL_SENTINEL, label: t('All') },
                  { value: '<1d', label: lang === 'zh-Hans' ? '24 小时内' : '< 24 h' },
                  { value: '<7d', label: lang === 'zh-Hans' ? '7 天内' : '< 7 d' },
                  { value: '<30d', label: lang === 'zh-Hans' ? '30 天内' : '< 30 d' },
                  { value: '<1y', label: lang === 'zh-Hans' ? '1 年内' : '< 1 y' },
                ]}
              />

              <GlassSelect
                tempo="quick"
                label={t('Git status')}
                className={COMPACT_SELECT_CLS}
                value={filters.git || ALL_SENTINEL}
                onValueChange={(git) =>
                  update({ git: !git || git === ALL_SENTINEL ? '' : git })
                }
                options={[
                  { value: ALL_SENTINEL, label: t('Any status') },
                  { value: 'modified', label: t('Git status: modified') },
                  { value: 'staged', label: t('Git status: staged') },
                  { value: 'untracked', label: t('Git status: untracked') },
                  { value: 'tracked', label: t('Git status: tracked') },
                  { value: 'conflict', label: t('Git status: conflict') },
                  { value: 'clean', label: t('Git status: clean') },
                  { value: 'ignored', label: t('Git status: ignored') },
                ]}
              />
            </div>

            <div className="space-y-1">
              <div className="text-[11px] font-medium opacity-75">{t('Extensions')}</div>
              <GlassInput
                size="sm"
                material={inputLook.material}
                tint={inputLook.tint}
                blur={inputLook.blur}
                optics={inputLook.optics}
                className={`!w-full [&_[data-glass-drop]]:!text-neutral-800 dark:[&_[data-glass-drop]]:!text-neutral-100 ${inputLook.className}`}
                value={filters.ext}
                onValueChange={(ext) => update({ ext })}
                placeholder={t('e.g. rs, tsx, md')}
                clearLabel={t('Clear')}
              />
            </div>

            <div className="space-y-1.5">
              <div className="text-[11px] font-medium opacity-75">{t('Case')}</div>
              <LiquidGlassTabs
                aria-label={t('Case')}
                size="sm"
                appearance={appearance}
                resolvedTheme={resolvedTheme}
                className={`!w-full *:flex-1 ${tabsLook.trackClassName}`}
                highlightClassName={tabsLook.highlightClassName}
                value={filters.caseMode}
                onValueChange={(caseMode) => update({ caseMode })}
                options={[
                  { value: 'smart', label: t('Smart') },
                  { value: 'sensitive', label: t('Sensitive') },
                  { value: 'insensitive', label: t('Insensitive') },
                ]}
              />
            </div>

            <div className="px-1.5 pt-0.5 pb-1">
              <RangeSlider
                size="sm"
                min={0}
                max={5}
                step={1}
                theme={resolvedTheme}
                restFrost={frosted ? 0.55 : 0.08}
                label={t('Context: %lld', filters.context)}
                value={filters.context}
                onChange={(context) => update({ context })}
              />
            </div>

            <div className="flex flex-col gap-2.5 border-t border-current/10 pt-2.5 [&>div]:flex [&>div]:w-full [&>div]:justify-between">
              <Switch
                size="sm"
                theme={resolvedTheme}
                labelSide="left"
                label={t('Prefer recent files')}
                checked={filters.boost}
                onChange={(boost) => update({ boost })}
              />
              <Switch
                size="sm"
                theme={resolvedTheme}
                labelSide="left"
                label={t('Hide gitignored files')}
                checked={filters.hideIgnored}
                onChange={(hideIgnored) => update({ hideIgnored })}
              />
            </div>
          </div>

          <div className="flex justify-end pt-1">
            <GlassButton
              size="sm"
              material="tinted"
              className="!h-8 bg-[#007aff] !px-4 !text-xs text-white dark:bg-[#0a84ff]"
              onClick={() => setOpen(false)}
            >
              {t('Done')}
            </GlassButton>
          </div>
        </div>
      </PopoverContent>
    </Popover>
  )
}
