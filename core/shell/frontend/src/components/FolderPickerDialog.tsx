import { useCallback, useEffect, useMemo, useState } from 'react'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import {
  GlassDialog,
  GlassDialogClose,
  GlassDialogContent,
  GlassDialogFooter,
  GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import {
  canonPath,
  computeFinalFolders,
  formatDurationSeconds,
  pathKey,
  uniquePaths,
} from '@/lib/folderSelection'
import { appApi } from '@/lib/tauri'
import { glassDialogPropsFor, type ResolvedTheme } from '@/lib/theme'
import type { AppearanceStyle, EstimateAnswer } from '@/lib/types'
import { FolderTreePicker } from './FolderTreePicker'

interface FolderPickerDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  codeMode: boolean
  resolvedTheme: ResolvedTheme
  appearance: AppearanceStyle
  onSaved?: () => void
}

export function FolderPickerDialog({
  open,
  onOpenChange,
  codeMode,
  resolvedTheme,
  appearance,
  onSaved,
}: FolderPickerDialogProps) {
  const { t } = useI18n()
  const dialogLook = glassDialogPropsFor(appearance, resolvedTheme)

  const [rows, setRows] = useState<string[]>([])
  const [chosen, setChosen] = useState<string[]>([])
  const [skipped, setSkipped] = useState<string[]>([])
  const [estimates, setEstimates] = useState<Map<string, EstimateAnswer>>(new Map())
  const [estimating, setEstimating] = useState(false)
  const [loading, setLoading] = useState(false)
  const [saving, setSaving] = useState(false)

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
        // Ignore transient estimation errors when permissions are pending.
      } finally {
        setEstimating(false)
      }
    },
    [codeMode],
  )

  useEffect(() => {
    if (!open) return
    let active = true
    setLoading(true)
    setEstimates(new Map())
    appApi
      .setupInfo(codeMode)
      .then((res) => {
        if (!active) return
        const allRows = uniquePaths([...(res.offered || []), ...(res.chosen || [])].map(canonPath))
        setRows(allRows)
        setChosen((res.chosen || []).map(canonPath))
        setSkipped((res.skipped || []).map(canonPath))
        if (allRows.length) runEstimate(allRows)
      })
      .catch((err) => toast.error(String(err)))
      .finally(() => {
        if (active) setLoading(false)
      })
    return () => {
      active = false
    }
  }, [codeMode, open, runEstimate])

  const { finalFolders, finalSkips } = useMemo(
    () => computeFinalFolders(chosen, skipped),
    [chosen, skipped],
  )

  const totalSeconds = useMemo(() => {
    let sec = 0
    for (const row of finalFolders) {
      const est = estimates.get(pathKey(row))
      if (est) sec += est.seconds ?? 0
    }
    return sec
  }, [estimates, finalFolders])

  const handleSave = async () => {
    setSaving(true)
    try {
      if (codeMode) {
        await appApi.setCodeFolders(finalFolders, finalSkips)
      } else {
        await appApi.applySetupFolders(finalFolders, finalSkips)
      }
      onSaved?.()
      onOpenChange(false)
    } catch (err) {
      toast.error(String(err))
    } finally {
      setSaving(false)
    }
  }

  return (
    <GlassDialog open={open} onOpenChange={onOpenChange}>
      <GlassDialogContent
        tint={dialogLook.tint}
        blur={dialogLook.blur}
        optics={dialogLook.optics}
        className="!w-[min(42rem,calc(100vw-2rem))] !p-5"
      >
        <GlassDialogTitle>
          {codeMode ? t('Code Folders') : t('Folders to search')}
        </GlassDialogTitle>

        <div className="max-h-[58vh] min-h-[160px] overflow-x-hidden overflow-y-auto pr-1">
          {loading ? (
            <div className="flex h-36 items-center justify-center text-xs opacity-65">
              {t('Loading…')}
            </div>
          ) : (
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
        </div>

        <GlassDialogFooter>
          <div className="mr-auto self-center text-xs opacity-70 tabular-nums">
            {finalFolders.length > 0 && !codeMode && totalSeconds > 0
              ? t('First pass: about %@', formatDurationSeconds(totalSeconds))
              : ''}
          </div>
          <GlassDialogClose>{t('Cancel')}</GlassDialogClose>
          <GlassButton
            size="sm"
            material="tinted"
            className="bg-[#007aff] text-white dark:bg-[#0a84ff]"
            disabled={saving || loading}
            onClick={handleSave}
          >
            {t('Done')}
          </GlassButton>
        </GlassDialogFooter>
      </GlassDialogContent>
    </GlassDialog>
  )
}
