import { ChevronLeft, ChevronRight } from 'lucide-react'
import { useEffect } from 'react'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import {
  GlassDialog,
  GlassDialogClose,
  GlassDialogContent,
  GlassDialogFooter,
  GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog'
import { useI18n } from '@/i18n'
import { isMacHost } from '@/lib/tauri'
import { glassButtonPropsFor, glassDialogPropsFor, type ResolvedTheme } from '@/lib/theme'
import type { AppearanceStyle, CombinedResultDto } from '@/lib/types'
import { PreviewDetail } from './PreviewDetail'

interface QuickPreviewDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  result: CombinedResultDto | null
  resolvedTheme?: ResolvedTheme
  appearance?: AppearanceStyle
  canPrev: boolean
  canNext: boolean
  onMove: (delta: number) => void
  onOpen: (id: string, line?: number | null) => void
  onReveal: (id: string) => void
  onCopyFile: (id: string) => void
  onCopyPath: (id: string) => void
  onUseScope: (folder: string, id: string) => void
}

export function QuickPreviewDialog({
  open,
  onOpenChange,
  result,
  resolvedTheme = 'light',
  appearance = 'liquid-glass',
  canPrev,
  canNext,
  onMove,
  onOpen,
  onReveal,
  onCopyFile,
  onCopyPath,
  onUseScope,
}: QuickPreviewDialogProps) {
  const { t } = useI18n()
  const dialogLook = glassDialogPropsFor(appearance, resolvedTheme)
  const btnLook = glassButtonPropsFor(appearance, resolvedTheme)

  useEffect(() => {
    if (!open) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'ArrowUp' || event.key === 'ArrowLeft') {
        event.preventDefault()
        onMove(-1)
      } else if (event.key === 'ArrowDown' || event.key === 'ArrowRight') {
        event.preventDefault()
        onMove(1)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [open, onMove])

  return (
    <GlassDialog open={open && result !== null} onOpenChange={onOpenChange}>
      <GlassDialogContent
        tint={dialogLook.tint}
        blur={dialogLook.blur}
        optics={dialogLook.optics}
        className="!w-[min(48rem,calc(100vw-2rem))] !p-5"
      >
        <div className="flex min-w-0 items-center justify-between gap-2">
          <GlassDialogTitle className="min-w-0 flex-1 truncate">
            {result ? t('Preview of %@', result.name) : t(isMacHost() ? 'Quick Look' : 'Preview')}
          </GlassDialogTitle>
          <div className="flex items-center gap-1">
            <GlassButton
              size="sm"
              material={btnLook.material}
              tint={btnLook.tint}
              className={`!h-7 !px-2 ${btnLook.className}`}
              disabled={!canPrev}
              aria-label="Previous"
              onClick={() => onMove(-1)}
            >
              <ChevronLeft className="size-4" />
            </GlassButton>
            <GlassButton
              size="sm"
              material={btnLook.material}
              tint={btnLook.tint}
              className={`!h-7 !px-2 ${btnLook.className}`}
              disabled={!canNext}
              aria-label="Next"
              onClick={() => onMove(1)}
            >
              <ChevronRight className="size-4" />
            </GlassButton>
          </div>
        </div>

        {result && (
          <div className="min-h-[260px] w-full min-w-0 max-h-[65vh]">
            <PreviewDetail
              result={result}
              variant="dialog"
              resolvedTheme={resolvedTheme}
              appearance={appearance}
              onOpen={onOpen}
              onReveal={onReveal}
              onCopyFile={onCopyFile}
              onCopyPath={onCopyPath}
              onUseScope={(folder, id) => {
                onUseScope(folder, id)
                onOpenChange(false)
              }}
            />
          </div>
        )}

        <GlassDialogFooter>
          <GlassDialogClose>{t('Close')}</GlassDialogClose>
        </GlassDialogFooter>
      </GlassDialogContent>
    </GlassDialog>
  )
}
