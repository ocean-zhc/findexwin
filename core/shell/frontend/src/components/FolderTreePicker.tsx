import { ChevronDown, ChevronRight, FolderPlus } from 'lucide-react'
import { useState } from 'react'
import { Checkbox } from '@/components/liquid-glass/controls/Checkbox'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { useI18n } from '@/i18n'
import { basenameOf, formatBytes } from '@/lib/format'
import {
  canonPath,
  formatDurationSeconds,
  isPathSearched,
  parentOfPath,
  pathKey,
  samePath,
} from '@/lib/folderSelection'
import { appApi } from '@/lib/tauri'
import { glassButtonPropsFor, type ResolvedTheme } from '@/lib/theme'
import type { AppearanceStyle, EstimateAnswer } from '@/lib/types'

interface FolderTreePickerProps {
  codeMode: boolean
  rows: string[]
  chosen: string[]
  skipped: string[]
  estimates: Map<string, EstimateAnswer>
  estimating: boolean
  resolvedTheme: ResolvedTheme
  appearance: AppearanceStyle
  onRowsChange: (next: string[]) => void
  onSelectionChange: (chosen: string[], skipped: string[]) => void
  onEstimate: (paths: string[]) => void
}

export function FolderTreePicker({
  codeMode,
  rows,
  chosen,
  skipped,
  estimates,
  estimating,
  resolvedTheme,
  appearance,
  onRowsChange,
  onSelectionChange,
  onEstimate,
}: FolderTreePickerProps) {
  const { lang, t } = useI18n()
  const [openFolders, setOpenFolders] = useState<Set<string>>(new Set())
  const btnLook = glassButtonPropsFor(appearance, resolvedTheme)

  const toggleFolder = (folder: string) => {
    const currently = isPathSearched(folder, chosen, skipped)
    const nextSkipped = skipped.filter((s) => !samePath(parentOfPath(s), folder))
    const nextChosen = chosen.filter((c) => !samePath(parentOfPath(c), folder))
    if (currently) {
      onSelectionChange(
        nextChosen.filter((c) => !samePath(c, folder)),
        [...nextSkipped, folder],
      )
    } else {
      onSelectionChange(
        [...nextChosen, folder],
        nextSkipped.filter((s) => !samePath(s, folder)),
      )
    }
  }

  const toggleSubfolder = (sub: string) => {
    if (isPathSearched(sub, chosen, skipped)) {
      onSelectionChange(
        chosen.filter((c) => !samePath(c, sub)),
        [...skipped, sub],
      )
    } else {
      onSelectionChange(
        [...chosen, sub],
        skipped.filter((s) => !samePath(s, sub)),
      )
    }
  }

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold">
            {codeMode ? t('Check the folders with your code') : t('What should Findex search?')}
          </h2>
          <p className="text-xs opacity-70">
            {t('Pick folders, or open one to pick some of its subfolders. You can change this anytime in Settings.')}
          </p>
        </div>
        <GlassButton
          size="sm"
          material={btnLook.material}
          tint={btnLook.tint}
          className={btnLook.className}
          icon={<FolderPlus />}
          iconPosition="start"
          onClick={async () => {
            const picked = await appApi.pickFolders()
            if (picked.length) {
              const added = picked.map(canonPath).filter((p) => !rows.some((r) => samePath(r, p)))
              if (added.length) {
                onRowsChange([...rows, ...added])
                onSelectionChange([...chosen, ...added], skipped)
                onEstimate(added)
              }
            }
          }}
        >
          {t('Add Folder…')}
        </GlassButton>
      </div>

      {!rows.length ? (
        <div className="rounded-2xl border border-dashed border-black/12 px-4 py-6 text-center text-xs opacity-65 dark:border-white/15">
          {codeMode
            ? t('No code folders yet. Add the folders that hold your projects.')
            : t('No folders yet. Add the ones Findex should search.')}
        </div>
      ) : (
        <div className="space-y-2">
          {rows.map((folder) => {
            const est = estimates.get(pathKey(folder))
            const subs = est?.subfolders ?? []
            const expanded = openFolders.has(pathKey(folder)) && subs.length > 0
            const checked = isPathSearched(folder, chosen, skipped)
            return (
              <div
                key={folder}
                className="rounded-2xl border border-black/8 bg-black/[0.03] px-3 py-2 dark:border-white/10 dark:bg-white/[0.04]"
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2">
                    <button
                      type="button"
                      disabled={!subs.length}
                      onClick={() => {
                        setOpenFolders((prev) => {
                          const next = new Set(prev)
                          const key = pathKey(folder)
                          if (next.has(key)) next.delete(key)
                          else next.add(key)
                          return next
                        })
                      }}
                      className="grid size-6 cursor-pointer place-items-center rounded-lg hover:bg-current/10 disabled:opacity-25"
                    >
                      {expanded ? (
                        <ChevronDown className="size-3.5" />
                      ) : (
                        <ChevronRight className="size-3.5" />
                      )}
                    </button>

                    <Checkbox
                      size="sm"
                      shape="rounded"
                      theme={resolvedTheme}
                      checked={checked}
                      label={basenameOf(folder)}
                      onChange={() => toggleFolder(folder)}
                    />
                  </div>

                  <div className="text-right text-xs opacity-65 tabular-nums">
                    {est
                      ? est.readable === false || est.failed
                        ? t('Unreadable folder')
                        : `${formatDurationSeconds(est.seconds ?? 0)} · ${formatBytes(est.bytes ?? 0, lang)}`
                      : estimating
                        ? t('Loading…')
                        : ''}
                  </div>
                </div>

                {expanded && (
                  <div className="mt-2 space-y-1.5 border-t border-current/10 pl-8 pt-2">
                    {subs.slice(0, 12).map((sub) => (
                      <div
                        key={sub.folder}
                        className="flex items-center justify-between gap-2 text-xs"
                      >
                        <Checkbox
                          size="sm"
                          shape="rounded"
                          theme={resolvedTheme}
                          checked={isPathSearched(sub.folder, chosen, skipped)}
                          label={basenameOf(sub.folder)}
                          onChange={() => toggleSubfolder(sub.folder)}
                        />
                        <span className="opacity-60 tabular-nums">
                          {formatDurationSeconds(sub.seconds ?? 0)}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )
          })}
        </div>
      )}
    </div>
  )
}
