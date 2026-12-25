import { useEffect, useState, type MouseEvent as ReactMouseEvent } from 'react'
import { useI18n } from '@/i18n'
import { formatModified } from '@/lib/format'
import { appApi, mediaUrl } from '@/lib/tauri'
import type { CombinedResultDto } from '@/lib/types'
import { ResultIcon, sourceLabelKey } from './ResultIcon'

interface ResultGridCardProps {
  result: CombinedResultDto
  selected: boolean
  onSelect: (id: string) => void
  onOpen: (id: string, line?: number | null) => void
  onContextMenu?: (event: ReactMouseEvent, result: CombinedResultDto) => void
}

const THUMB_ELIGIBLE_KINDS = new Set(['screenshots', 'images', 'video', 'documents'])

function extBadgeOf(name: string): string {
  const dot = name.lastIndexOf('.')
  if (dot < 0 || dot === name.length - 1) return ''
  return name.slice(dot + 1).toUpperCase().slice(0, 6)
}

export function ResultGridCard({
  result,
  selected,
  onSelect,
  onOpen,
  onContextMenu,
}: ResultGridCardProps) {
  const { lang, t } = useI18n()
  const [thumbFailed, setThumbFailed] = useState(false)
  const [thumbLoaded, setThumbLoaded] = useState(false)

  useEffect(() => {
    setThumbFailed(false)
    setThumbLoaded(false)
  }, [result.mediaToken])

  const wantsThumb = THUMB_ELIGIBLE_KINDS.has(result.kind) && !thumbFailed
  const firstLine = result.file?.matches[0]?.line ?? null
  const modified = result.file?.modified ?? result.semantic?.modified ?? null
  const badgeText = result.semantic?.place || extBadgeOf(result.name)

  return (
    <div
      role="option"
      aria-selected={selected}
      data-result-row=""
      data-result-id={result.id}
      data-thumbnail-loaded={thumbLoaded ? 'true' : undefined}
      draggable
      onDragStart={(e) => {
        e.dataTransfer?.setData('text/plain', result.path)
        appApi.dragOut(result.path).catch(() => {})
      }}
      onClick={() => onSelect(result.id)}
      onDoubleClick={() => onOpen(result.id, firstLine)}
      onContextMenu={(e) => onContextMenu?.(e, result)}
      className={`group flex min-w-0 cursor-pointer flex-col overflow-hidden rounded-2xl border p-1.5 transition-colors ${
        selected
          ? 'border-blue-500/40 bg-[var(--findex-surface-selected)] shadow-[inset_0_1px_0_rgba(255,255,255,0.65),0_2px_12px_rgba(10,132,255,0.14)] dark:border-sky-400/40 dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_4px_14px_rgba(0,0,0,0.34)]'
          : 'border-black/[0.06] bg-white/35 hover:bg-[var(--findex-surface-hover)] dark:border-white/[0.09] dark:bg-white/[0.04]'
      } ${result.isWeakOnly ? 'opacity-80' : ''}`}
    >
      <div className="relative aspect-[4/3] w-full overflow-hidden rounded-xl bg-black/[0.05] dark:bg-white/[0.06]">
        <div
          className={`flex size-full items-center justify-center ${thumbLoaded ? 'hidden' : ''}`}
        >
          <ResultIcon kind={result.kind} className="size-8 opacity-55" />
        </div>
        {wantsThumb && (
          <img
            src={mediaUrl('thumb', result.mediaToken, 360)}
            alt={result.name}
            loading="lazy"
            onLoad={() => setThumbLoaded(true)}
            onError={() => setThumbFailed(true)}
            className={`absolute inset-0 size-full object-cover transition-transform duration-200 group-hover:scale-[1.03] ${
              thumbLoaded ? 'opacity-100' : 'opacity-0'
            }`}
          />
        )}

        {result.sources[0] && (
          <span className="absolute top-1.5 left-1.5 rounded-full bg-black/55 px-2 py-0.5 text-[9.5px] font-medium text-white backdrop-blur-md">
            {t(sourceLabelKey(result.sources[0]))}
          </span>
        )}
        {badgeText && (
          <span className="absolute right-1.5 bottom-1.5 rounded-full bg-black/55 px-2 py-0.5 font-mono text-[9.5px] font-medium text-white backdrop-blur-md tabular-nums">
            {badgeText}
          </span>
        )}
      </div>

      <div className="min-w-0 px-1 pt-2 pb-0.5">
        <div className="truncate text-[12px] font-semibold" title={result.name}>
          {result.name}
        </div>
        <div className="mt-0.5 flex items-center justify-between gap-2 text-[10.5px] opacity-60">
          <span className="min-w-0 truncate">{result.folder}</span>
          {modified != null && modified > 0 && (
            <span className="shrink-0">{formatModified(modified, lang)}</span>
          )}
        </div>
      </div>
    </div>
  )
}
