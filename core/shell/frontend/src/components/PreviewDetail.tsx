import {
  AppWindow,
  ChevronDown,
  Copy,
  Ellipsis,
  ExternalLink,
  Eye,
  FileCode2,
  FolderOpen,
  FolderSearch,
  Play,
} from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import {
  GlassButtonGroup,
  GlassButtonGroupItem,
  GlassButtonGroupSeparator,
} from '@/components/liquid-glass/glass-button-group'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import {
  GlassDropdownMenu,
  GlassDropdownMenuContent,
  GlassDropdownMenuItem,
  GlassDropdownMenuSeparator,
  GlassDropdownMenuTrigger,
} from '@/components/liquid-glass/glass-dropdown-menu'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import {
  formatBytes,
  formatModified,
  highlightUtf16Ranges,
} from '@/lib/format'
import { appApi, isMacHost, mediaUrl } from '@/lib/tauri'
import {
  glassButtonGroupPropsFor,
  glassCardPropsFor,
  glassPopoverSurfaceClassFor,
  type ResolvedTheme,
} from '@/lib/theme'
import type {
  AppearanceStyle,
  CombinedResultDto,
  OpenWithApp,
  TextPreview,
} from '@/lib/types'
import { ResultIcon, sourceLabelKey } from './ResultIcon'

interface PreviewDetailProps {
  result: CombinedResultDto
  variant?: 'pane' | 'dialog'
  resolvedTheme?: ResolvedTheme
  appearance?: AppearanceStyle
  onOpen: (id: string, line?: number | null) => void
  onReveal: (id: string) => void
  onCopyFile: (id: string) => void
  onCopyPath: (id: string) => void
  onUseScope: (folder: string, id: string) => void
  onQuickLook?: () => void
}

const IMAGE_PREVIEW_EXTS = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg'])
const TEXT_PREVIEW_EXTS = new Set([
  'txt', 'md', 'markdown', 'rs', 'ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs',
  'py', 'swift', 'go', 'c', 'cc', 'cpp', 'h', 'hpp', 'java', 'kt', 'rb',
  'sh', 'zsh', 'bash', 'json', 'yaml', 'yml', 'toml', 'css', 'scss', 'html',
  'xml', 'sql', 'typ', 'csv', 'log', 'ini', 'conf', 'lock',
])

function extOf(name: string): string {
  const dot = name.lastIndexOf('.')
  return dot >= 0 ? name.slice(dot + 1).toLowerCase() : ''
}

function parentDirOf(path: string): string {
  const idx = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  return idx > 0 ? path.slice(0, idx) : path
}

function formatMediaSeconds(sec: number): string {
  const total = Math.max(0, Math.floor(sec))
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  return `${m}:${String(s).padStart(2, '0')}`
}

export function PreviewDetail({
  result,
  variant = 'pane',
  resolvedTheme = 'light',
  appearance = 'liquid-glass',
  onOpen,
  onReveal,
  onCopyFile,
  onCopyPath,
  onUseScope,
  onQuickLook,
}: PreviewDetailProps) {
  const { lang, t } = useI18n()
  const btnGroupLook = glassButtonGroupPropsFor(appearance, resolvedTheme)
  const surfaceCls = glassPopoverSurfaceClassFor(appearance)
  const [textPreview, setTextPreview] = useState<TextPreview | null>(null)
  const [textLoading, setTextLoading] = useState(false)
  const [imgFallbackThumb, setImgFallbackThumb] = useState(false)
  const [imgFailed, setImgFailed] = useState(false)
  const [pdfThumbFailed, setPdfThumbFailed] = useState(false)
  const [openWithList, setOpenWithList] = useState<OpenWithApp[] | null>(null)
  const videoRef = useRef<HTMLVideoElement>(null)
  const audioRef = useRef<HTMLAudioElement>(null)
  const autoSeekedSrcRef = useRef<string | null>(null)

  const ext = extOf(result.name)
  const isImage =
    result.kind === 'screenshots' ||
    result.kind === 'images' ||
    IMAGE_PREVIEW_EXTS.has(ext)
  const isVideo = result.kind === 'video'
  const isAudio = result.kind === 'audio'
  const isPdf = ext === 'pdf' || result.semantic?.kind === 'pdf'
  const isTextLike =
    result.kind === 'code' ||
    (result.kind === 'documents' && TEXT_PREVIEW_EXTS.has(ext)) ||
    TEXT_PREVIEW_EXTS.has(ext) ||
    Boolean(result.file?.matches.length)

  useEffect(() => {
    let alive = true
    setImgFallbackThumb(false)
    setImgFailed(false)
    setPdfThumbFailed(false)
    autoSeekedSrcRef.current = null
    setOpenWithList(null)
    appApi
      .openWithApps(result.id)
      .then((apps) => {
        if (alive) setOpenWithList(apps)
      })
      .catch(() => {
        if (alive) setOpenWithList([])
      })
    setTextPreview(null)
    if (!isImage && !isVideo && !isAudio && isTextLike) {
      setTextLoading(true)
      appApi
        .readTextPreview(result.mediaToken)
        .then((res) => {
          if (alive) setTextPreview(res)
        })
        .catch(() => {
          if (alive) setTextPreview(null)
        })
        .finally(() => {
          if (alive) setTextLoading(false)
        })
    } else {
      setTextLoading(false)
    }
    return () => {
      alive = false
    }
  }, [result.id, result.mediaToken, isImage, isVideo, isAudio, isTextLike])

  const loadOpenWith = () => {
    if (openWithList !== null) return
    appApi
      .openWithApps(result.id)
      .then((apps) => setOpenWithList(apps))
      .catch(() => setOpenWithList([]))
  }

  const fileSize = result.file?.size ?? result.semantic?.size ?? null
  const modified = result.file?.modified ?? result.semantic?.modified ?? null
  const firstLine = result.file?.matches[0]?.line ?? null
  const mediaFocus = result.semantic?.focus ?? result.semantic?.loc ?? null
  const mediaSrc =
    mediaFocus != null
      ? `${mediaUrl('file', result.mediaToken)}#t=${Math.max(0, Math.floor(mediaFocus))}`
      : mediaUrl('file', result.mediaToken)

  const inner = (
    <div className="flex h-full min-h-0 w-full min-w-0 flex-col gap-3 overflow-hidden">
      {/* Header */}
      <div className="flex min-w-0 items-start gap-3">
        <div className="grid size-10 shrink-0 place-items-center rounded-2xl bg-current/8">
          <ResultIcon kind={result.kind} className="size-5 opacity-80" />
        </div>
        <div className="min-w-0 flex-1">
          <h3 className="max-w-full truncate text-sm font-semibold" title={result.name}>
            {result.name}
          </h3>
          <p className="max-w-full truncate text-xs opacity-65" title={result.path}>
            {result.folder}
          </p>
        </div>
      </div>

      {/* Media / Excerpt / Code body */}
      <div className="min-h-0 w-full min-w-0 flex-1 overflow-auto rounded-2xl border border-black/8 bg-black/[0.03] p-3 dark:border-white/10 dark:bg-white/[0.04]">
        {isImage && !imgFailed ? (
          <div className="flex h-full min-h-[160px] w-full min-w-0 items-center justify-center">
            <img
              src={
                IMAGE_PREVIEW_EXTS.has(ext) && !imgFallbackThumb
                  ? mediaUrl('file', result.mediaToken)
                  : mediaUrl('thumb', result.mediaToken, 512)
              }
              alt={result.name}
              onError={() => {
                if (IMAGE_PREVIEW_EXTS.has(ext) && !imgFallbackThumb) {
                  setImgFallbackThumb(true)
                } else {
                  setImgFailed(true)
                }
              }}
              className="max-h-[340px] max-w-full rounded-xl object-contain shadow-sm"
            />
          </div>
        ) : isVideo ? (
          <div className="space-y-2">
            {mediaFocus != null && mediaFocus > 0 && (
              <button
                type="button"
                onClick={() => {
                  const el = videoRef.current
                  if (el) {
                    el.currentTime = mediaFocus
                    el.play().catch(() => {})
                  }
                }}
                className="inline-flex cursor-pointer items-center gap-1.5 rounded-full bg-[#007aff]/12 px-3 py-1 text-[11px] font-medium text-[#005fcc] transition-colors hover:bg-[#007aff]/20 dark:bg-sky-400/15 dark:text-sky-200 dark:hover:bg-sky-400/24"
              >
                <Play className="size-3 shrink-0 fill-current" />
                <span>
                  {t('Matched moment · %@', result.semantic?.place || formatMediaSeconds(mediaFocus))}
                </span>
                <span className="opacity-70">· {t('Jump & Play')}</span>
              </button>
            )}
            <video
              ref={videoRef}
              key={mediaSrc}
              controls
              preload="metadata"
              src={mediaSrc}
              onLoadedMetadata={(e) => {
                if (mediaFocus != null && mediaFocus > 0 && autoSeekedSrcRef.current !== mediaSrc) {
                  autoSeekedSrcRef.current = mediaSrc
                  e.currentTarget.currentTime = mediaFocus
                }
              }}
              className="max-h-[300px] w-full rounded-xl bg-black"
            />
          </div>
        ) : isAudio ? (
          <div className="flex flex-col items-center gap-3 py-6">
            <div className="grid size-14 place-items-center rounded-full bg-current/10">
              <ResultIcon kind="audio" className="size-7 opacity-80" />
            </div>
            {mediaFocus != null && mediaFocus > 0 && (
              <button
                type="button"
                onClick={() => {
                  const el = audioRef.current
                  if (el) {
                    el.currentTime = mediaFocus
                    el.play().catch(() => {})
                  }
                }}
                className="inline-flex cursor-pointer items-center gap-1.5 rounded-full bg-[#007aff]/12 px-3 py-1 text-[11px] font-medium text-[#005fcc] transition-colors hover:bg-[#007aff]/20 dark:bg-sky-400/15 dark:text-sky-200 dark:hover:bg-sky-400/24"
              >
                <Play className="size-3 shrink-0 fill-current" />
                <span>
                  {t('Matched moment · %@', result.semantic?.place || formatMediaSeconds(mediaFocus))}
                </span>
                <span className="opacity-70">· {t('Jump & Play')}</span>
              </button>
            )}
            <audio
              ref={audioRef}
              key={mediaSrc}
              controls
              preload="metadata"
              src={mediaSrc}
              onLoadedMetadata={(e) => {
                if (mediaFocus != null && mediaFocus > 0 && autoSeekedSrcRef.current !== mediaSrc) {
                  autoSeekedSrcRef.current = mediaSrc
                  e.currentTarget.currentTime = mediaFocus
                }
              }}
              className="w-full"
            />
          </div>
        ) : isPdf && !result.file?.matches.length ? (
          <div className="flex flex-col items-center gap-3">
            {(result.semantic?.place || (result.semantic?.loc != null && result.semantic.loc > 0)) && (
              <button
                type="button"
                onClick={() => onOpen(result.id, null)}
                className="inline-flex cursor-pointer items-center gap-1.5 self-start rounded-full bg-[#007aff]/12 px-3 py-1 text-[11px] font-medium text-[#005fcc] transition-colors hover:bg-[#007aff]/20 dark:bg-sky-400/15 dark:text-sky-200 dark:hover:bg-sky-400/24"
              >
                <ExternalLink className="size-3 shrink-0" />
                <span>
                  {t(
                    'Matched at %@ · Open here',
                    result.semantic?.place || `p. ${Math.trunc(result.semantic?.loc ?? 1)}`,
                  )}
                </span>
              </button>
            )}
            {!pdfThumbFailed ? (
              <img
                src={mediaUrl('thumb', result.mediaToken, 512)}
                alt={result.name}
                onError={() => setPdfThumbFailed(true)}
                className="max-h-[260px] max-w-full rounded-xl object-contain shadow-sm"
              />
            ) : (
              <div className="flex h-28 w-full flex-col items-center justify-center gap-2 rounded-xl bg-current/[0.04] text-xs opacity-65">
                <ResultIcon kind="documents" className="size-7 opacity-70" />
                <span>{result.name}</span>
              </div>
            )}
            {result.semantic?.excerpt && (
              <p className="w-full rounded-xl bg-current/[0.05] px-3 py-2 text-xs leading-relaxed whitespace-pre-wrap opacity-85">
                {result.semantic.excerpt}
              </p>
            )}
          </div>
        ) : result.file?.matches.length ? (
          <div className="space-y-1.5 font-mono text-xs">
            <div className="mb-2 text-[10px] font-semibold tracking-wide uppercase opacity-55">
              {t('MATCHING LINES')}
            </div>
            {result.file.matches.map((m, idx) => (
              <button
                key={`${m.line}-${idx}`}
                type="button"
                onClick={() => onOpen(result.id, m.line)}
                className="flex w-full cursor-pointer items-start gap-2 rounded-lg px-2 py-1 text-left transition-colors hover:bg-current/8"
              >
                <span className="w-10 shrink-0 text-right tabular-nums opacity-50">
                  {m.line}
                </span>
                <span className="min-w-0 flex-1 break-all whitespace-pre-wrap">
                  {highlightUtf16Ranges(m.text, m.rangesUtf16).map((seg, i) =>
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
            ))}
            {textPreview && (
              <details className="pt-2">
                <summary className="cursor-pointer text-[11px] font-sans opacity-65 hover:opacity-90">
                  {t('%@ lines', String(textPreview.lineCount))}
                </summary>
                <pre className="mt-2 max-h-60 overflow-auto rounded-lg bg-black/5 p-2 text-[11px] leading-relaxed whitespace-pre-wrap break-words dark:bg-white/5">
                  {textPreview.text}
                </pre>
              </details>
            )}
          </div>
        ) : textLoading ? (
          <div className="flex h-36 items-center justify-center text-xs opacity-60">
            {t('Loading preview')}
          </div>
        ) : textPreview ? (
          <pre className="max-h-[360px] overflow-auto font-mono text-[11px] leading-relaxed whitespace-pre-wrap break-words">
            {textPreview.text}
          </pre>
        ) : result.semantic?.excerpt ? (
          <div className="space-y-2 text-xs leading-relaxed">
            {result.semantic.place && (
              <span className="inline-block rounded-full bg-current/10 px-2 py-0.5 text-[11px] font-medium">
                {result.semantic.place}
              </span>
            )}
            <p className="whitespace-pre-wrap opacity-85">{result.semantic.excerpt}</p>
          </div>
        ) : (
          <div className="flex h-36 flex-col items-center justify-center gap-2 text-xs opacity-55">
            <FileCode2 className="size-6" />
            <span>{t('Preview unavailable')}</span>
          </div>
        )}
      </div>

      {/* Metadata */}
      <dl className="grid grid-cols-2 gap-x-3 gap-y-1.5 text-xs">
        {fileSize != null && (
          <div>
            <dt className="text-[10px] opacity-55">{t('Size')}</dt>
            <dd className="font-medium tabular-nums">{formatBytes(fileSize, lang)}</dd>
          </div>
        )}
        {modified != null && modified > 0 && (
          <div>
            <dt className="text-[10px] opacity-55">{t('Modified')}</dt>
            <dd className="font-medium">{formatModified(modified, lang)}</dd>
          </div>
        )}
        <div className="col-span-2">
          <dt className="text-[10px] opacity-55">{t('Matched by')}</dt>
          <dd className="mt-0.5 flex flex-wrap gap-1">
            {result.sources.map((src) => (
              <span
                key={src}
                className="rounded-full bg-current/8 px-2 py-0.5 text-[11px] font-medium"
              >
                {t(sourceLabelKey(src))}
              </span>
            ))}
          </dd>
        </div>
      </dl>

      {/* Action toolbar */}
      <div className="flex min-w-0 flex-wrap items-center justify-between gap-2 pt-0.5">
        <GlassDropdownMenu over="edge" from="bottom" tempo="quick">
          <GlassButtonGroup
            size="sm"
            material={btnGroupLook.material}
            tint={btnGroupLook.tint}
            className={btnGroupLook.className}
            aria-label={t('Open')}
          >
            <GlassButtonGroupItem onClick={() => onOpen(result.id, firstLine)}>
              <ExternalLink />
              <span>{t('Open')}</span>
            </GlassButtonGroupItem>
            <GlassDropdownMenuTrigger asChild>
              <GlassButtonGroupItem
                aria-label={t('Open With')}
                onClick={loadOpenWith}
              >
                <ChevronDown />
              </GlassButtonGroupItem>
            </GlassDropdownMenuTrigger>
            <GlassButtonGroupSeparator />
            <GlassButtonGroupItem reveal={t('Reveal')} onClick={() => onReveal(result.id)}>
              <FolderOpen />
            </GlassButtonGroupItem>
            <GlassButtonGroupItem reveal={t('Copy File')} onClick={() => onCopyFile(result.id)}>
              <Copy />
            </GlassButtonGroupItem>
          </GlassButtonGroup>

          <GlassDropdownMenuContent align="start" className="min-w-[220px] !p-0">
            <div className={`rounded-3xl p-1.5 ${surfaceCls}`}>
              <GlassDropdownMenuItem
                className="!h-9 text-[13px]"
                onSelect={() => onCopyPath(result.id)}
              >
                <Copy />
                <span>{t('Copy Path')}</span>
              </GlassDropdownMenuItem>
              {onQuickLook && (
                <GlassDropdownMenuItem
                  className="!h-9 text-[13px]"
                  onSelect={onQuickLook}
                >
                  <Eye />
                  <span>{t(isMacHost() ? 'Quick Look' : 'Preview')}</span>
                </GlassDropdownMenuItem>
              )}
              <GlassDropdownMenuItem
                className="!h-9 text-[13px]"
                onSelect={() => onUseScope(parentDirOf(result.path), result.id)}
              >
                <FolderSearch />
                <span>{t('Use Parent Folder as Scope')}</span>
              </GlassDropdownMenuItem>
              {((openWithList && openWithList.length > 0) || isMacHost()) && (
                <GlassDropdownMenuSeparator />
              )}
              {((openWithList && openWithList.length > 0) || isMacHost()) && (
                <div className="px-3.5 pt-1 pb-0.5 text-[11px] font-medium opacity-75 select-none">
                  {t('Open With')}
                </div>
              )}
              {openWithList && openWithList.length > 0 && (
                <div className="max-h-[240px] overflow-y-auto">
                  {openWithList.map((app) => (
                    <GlassDropdownMenuItem
                      key={app.path}
                      className="!h-9 text-[13px]"
                      onSelect={() => {
                        appApi.openWithApp(result.id, app.path).catch((err) => {
                          toast.error(String(err))
                        })
                      }}
                    >
                      <AppWindow />
                      <span className="truncate">
                        {app.isDefault ? t('%@ (default)', app.name) : app.name}
                      </span>
                    </GlassDropdownMenuItem>
                  ))}
                </div>
              )}
              {isMacHost() && openWithList && openWithList.length > 0 && (
                <GlassDropdownMenuSeparator />
              )}
              {isMacHost() && (
                <GlassDropdownMenuItem
                  className="!h-9 text-[13px]"
                  onSelect={() => {
                    appApi.chooseOpenWithApp(result.id).catch((err) => {
                      toast.error(String(err))
                    })
                  }}
                >
                  <Ellipsis />
                  <span>{t('Other…')}</span>
                </GlassDropdownMenuItem>
              )}
            </div>
          </GlassDropdownMenuContent>
        </GlassDropdownMenu>
      </div>
    </div>
  )

  if (variant === 'dialog') {
    return inner
  }

  const cardLook = glassCardPropsFor(appearance, resolvedTheme, false)

  return (
    <GlassCard
      data-preview-pane=""
      material={cardLook.material}
      tint={cardLook.tint}
      blur={cardLook.blur}
      optics={cardLook.optics}
      className={`flex h-full min-h-0 w-full min-w-0 flex-col rounded-3xl p-4 ${cardLook.className}`}
    >
      {inner}
    </GlassCard>
  )
}
