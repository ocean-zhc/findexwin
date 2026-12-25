import { useEffect, useState, type MouseEvent as ReactMouseEvent } from 'react'
import { useI18n } from '@/i18n'
import {
  formatBytes,
  formatModified,
  highlightUtf16Ranges,
} from '@/lib/format'
import { appApi, mediaUrl } from '@/lib/tauri'
import type { CombinedResultDto } from '@/lib/types'
import { ResultIcon, sourceLabelKey } from './ResultIcon'

interface ResultRowProps {
  result: CombinedResultDto
  selected: boolean
  compact?: boolean
  onSelect: (id: string) => void
  onOpen: (id: string, line?: number | null) => void
  onContextMenu?: (event: ReactMouseEvent, result: CombinedResultDto) => void
}

const THUMB_ELIGIBLE_KINDS = new Set(['screenshots', 'images', 'video', 'documents'])

export function ResultRow({
  result,
  selected,
  compact = false,
  onSelect,
  onOpen,
  onContextMenu,
}: ResultRowProps) {
  const { lang, t } = useI18n()
  const [thumbFailed, setThumbFailed] = useState(false)
  const [thumbLoaded, setThumbLoaded] = useState(false)

  useEffect(() => {
    setThumbFailed(false)
    setThumbLoaded(false)
  }, [result.mediaToken])

  const wantsThumb = THUMB_ELIGIBLE_KINDS.has(result.kind) && !thumbFailed
  const firstLine = result.file?.matches[0]?.line ?? null
  const previewMatches = result.file?.matches.slice(0, compact ? 1 : 2) ?? []
  const fileSize = result.file?.size ?? result.semantic?.size ?? null
  const modified = result.file?.modified ?? result.semantic?.modified ?? null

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
      className={`group relative flex w-full min-w-0 cursor-pointer items-start gap-3 rounded-2xl border px-3 py-2 transition-colors ${
        selected
          ? 'border-blue-500/35 bg-[var(--findex-surface-selected)] shadow-[inset_0_1px_0_rgba(255,255,255,0.65),0_2px_10px_rgba(10,132,255,0.10)] dark:border-sky-400/35 dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_2px_12px_rgba(0,0,0,0.28)]'
          : 'border-transparent hover:bg-[var(--findex-surface-hover)]'
      } ${result.isWeakOnly ? 'opacity-80' : ''}`}
    >
      {/* Thumbnail or crisp vector icon */}
      <div
        className={`relative grid shrink-0 place-items-center overflow-hidden rounded-xl border border-black/8 bg-black/[0.04] dark:border-white/10 dark:bg-white/[0.06] ${
          compact ? 'size-9' : 'size-10'
        }`}
      >
        <ResultIcon
          kind={result.kind}
          className={`${compact ? 'size-4' : 'size-5'} opacity-75 ${thumbLoaded ? 'hidden' : ''}`}
        />
        {wantsThumb && (
          <img
            src={mediaUrl('thumb', result.mediaToken, 96)}
            alt=""
            loading="lazy"
            onLoad={() => setThumbLoaded(true)}
            onError={() => setThumbFailed(true)}
            className={`absolute inset-0 size-full object-cover ${thumbLoaded ? 'opacity-100' : 'opacity-0'}`}
          />
        )}
      </div>

      {/* Main metadata + excerpt / matching lines */}
      <div className="min-w-0 flex-1">
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-1.5">
            <span className="truncate text-[13px] font-semibold">{result.name}</span>
            {result.isWeakOnly && (
              <span className="shrink-0 rounded-full bg-current/8 px-1.5 py-0.5 text-[10px] opacity-65">
                {t('Weak suggestion')}
              </span>
            )}
            {result.file?.git && (
              <span className="shrink-0 rounded-full bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-medium text-amber-700 dark:text-amber-300">
                {result.file.git}
              </span>
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1">
            {result.sources.slice(0, compact ? 2 : 3).map((src) => (
              <span
                key={src}
                className="rounded-full bg-black/[0.06] px-1.5 py-0.5 text-[10px] font-medium opacity-75 dark:bg-white/10"
              >
                {t(sourceLabelKey(src))}
              </span>
            ))}
          </div>
        </div>

        <div className="mt-0.5 flex items-center gap-2 text-[11px] opacity-65">
          <span className="min-w-0 truncate">{result.folder}</span>
          {result.semantic?.place && (
            <span className="shrink-0 font-medium text-blue-600 dark:text-sky-300">
              {result.semantic.place}
            </span>
          )}
          {!compact && fileSize != null && (
            <span className="shrink-0 tabular-nums">{formatBytes(fileSize, lang)}</span>
          )}
          {!compact && modified != null && modified > 0 && (
            <span className="shrink-0">{formatModified(modified, lang)}</span>
          )}
        </div>

        {!compact && result.semantic?.excerpt && !previewMatches.length && (
          <p className="mt-1 line-clamp-1 text-[11px] opacity-75">
            {result.semantic.excerpt}
          </p>
        )}

        {previewMatches.length > 0 && (
          <div className="mt-1 space-y-0.5">
            {previewMatches.map((m, idx) => {
              const trimmed = m.text.trimStart()
              const lead = m.text.length - trimmed.length
              const shiftedRanges = m.rangesUtf16.map(
                ([start, end]): [number, number] => [start - lead, end - lead],
              )
              return (
                <button
                  key={`${m.line}-${idx}`}
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation()
                    onOpen(result.id, m.line)
                  }}
                  className="flex w-full cursor-pointer items-baseline gap-1.5 rounded-md px-1.5 py-0.5 text-left font-mono text-[11px] hover:bg-black/[0.06] dark:hover:bg-white/10"
                >
                  <span className="shrink-0 tabular-nums opacity-50">{m.line}</span>
                  <span className="min-w-0 flex-1 truncate">
                    {highlightUtf16Ranges(trimmed, shiftedRanges).map((seg, i) =>
                      seg.matched ? (
                        <mark
                          key={i}
                          className="rounded px-0.5 text-inherit"
                          style={{ backgroundColor: 'var(--findex-mark-bg)' }}
                        >
                          {seg.text}
                        </mark>
                      ) : (
                        <span key={i}>{seg.text}</span>
                      ),
                    )}
                  </span>
                </button>
              )
            })}
          </div>
        )}
      </div>
    </div>
  )
}
