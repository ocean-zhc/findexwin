import {
  AppWindow,
  Copy,
  Ellipsis,
  ExternalLink,
  Eye,
  FolderOpen,
  FolderSearch,
} from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { toast } from '@/components/liquid-glass/glass-toast'
import { useI18n } from '@/i18n'
import { parentOfPath } from '@/lib/folderSelection'
import { appApi, isMacHost } from '@/lib/tauri'
import { glassPopoverSurfaceClassFor } from '@/lib/theme'
import type { AppearanceStyle, CombinedResultDto, OpenWithApp } from '@/lib/types'

export interface ContextMenuState {
  result: CombinedResultDto
  x: number
  y: number
}

interface ResultContextMenuProps {
  menu: ContextMenuState | null
  appearance: AppearanceStyle
  onClose: () => void
  onOpen: (id: string, line?: number | null) => void
  onQuickLook: (result: CombinedResultDto) => void
  onReveal: (id: string) => void
  onCopyFile: (id: string) => void
  onCopyPath: (id: string) => void
  onUseScope: (folder: string) => void
}

const ITEM_CLS =
  'flex h-8 w-full cursor-pointer items-center gap-2 rounded-xl px-2.5 text-left text-[12.5px] font-medium text-neutral-900 outline-none transition-colors hover:bg-black/[0.07] focus-visible:bg-black/[0.07] dark:text-white/95 dark:hover:bg-white/[0.12] dark:focus-visible:bg-white/[0.12]'

export function ResultContextMenu({
  menu,
  appearance,
  onClose,
  onOpen,
  onQuickLook,
  onReveal,
  onCopyFile,
  onCopyPath,
  onUseScope,
}: ResultContextMenuProps) {
  const { t } = useI18n()
  const ref = useRef<HTMLDivElement>(null)
  const [openWithList, setOpenWithList] = useState<OpenWithApp[] | null>(null)
  const mac = isMacHost()

  useEffect(() => {
    if (!menu) {
      setOpenWithList(null)
      return
    }
    let alive = true
    setOpenWithList(null)
    appApi
      .openWithApps(menu.result.id)
      .then((apps) => {
        if (alive) setOpenWithList(apps)
      })
      .catch(() => {
        if (alive) setOpenWithList([])
      })
    return () => {
      alive = false
    }
  }, [menu])

  useEffect(() => {
    if (!menu) return
    const onMouseDown = (event: MouseEvent) => {
      if (ref.current && !ref.current.contains(event.target as Node)) {
        onClose()
      }
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        event.stopPropagation()
        onClose()
      }
    }
    const close = () => onClose()
    window.addEventListener('mousedown', onMouseDown, true)
    window.addEventListener('keydown', onKeyDown, true)
    window.addEventListener('blur', close)
    window.addEventListener('scroll', close, true)
    return () => {
      window.removeEventListener('mousedown', onMouseDown, true)
      window.removeEventListener('keydown', onKeyDown, true)
      window.removeEventListener('blur', close)
      window.removeEventListener('scroll', close, true)
    }
  }, [menu, onClose])

  if (!menu) return null

  const { result } = menu
  const firstLine = result.file?.matches[0]?.line ?? null
  const left = Math.max(8, Math.min(menu.x, window.innerWidth - 236))
  const top = Math.max(8, Math.min(menu.y, window.innerHeight - 320))

  return (
    <div
      ref={ref}
      role="menu"
      data-findex-popover=""
      style={{ left, top }}
      className={`fixed z-50 w-[228px] overflow-hidden rounded-2xl p-1.5 shadow-[0_18px_48px_rgba(15,23,42,0.22)] backdrop-blur-2xl dark:shadow-[0_20px_54px_rgba(0,0,0,0.55)] ${glassPopoverSurfaceClassFor(appearance)}`}
    >
      <button
        type="button"
        role="menuitem"
        className={ITEM_CLS}
        onClick={() => {
          onClose()
          onOpen(result.id, firstLine)
        }}
      >
        <ExternalLink className="size-3.5 shrink-0 opacity-75" />
        <span className="flex-1 truncate">{t('Open')}</span>
        <span className="text-[10.5px] opacity-55">↩</span>
      </button>
      <button
        type="button"
        role="menuitem"
        className={ITEM_CLS}
        onClick={() => {
          onClose()
          onQuickLook(result)
        }}
      >
        <Eye className="size-3.5 shrink-0 opacity-75" />
        <span className="flex-1 truncate">{t(mac ? 'Quick Look' : 'Preview')}</span>
        <span className="text-[10.5px] opacity-55">␣</span>
      </button>
      <button
        type="button"
        role="menuitem"
        className={ITEM_CLS}
        onClick={() => {
          onClose()
          onReveal(result.id)
        }}
      >
        <FolderOpen className="size-3.5 shrink-0 opacity-75" />
        <span className="flex-1 truncate">{t('Reveal')}</span>
        <span className="text-[10.5px] opacity-55">{mac ? '⌘↩' : 'Ctrl+↩'}</span>
      </button>

      <div className="my-1 h-px bg-black/[0.08] dark:bg-white/[0.12]" />

      <button
        type="button"
        role="menuitem"
        className={ITEM_CLS}
        onClick={() => {
          onClose()
          onCopyFile(result.id)
        }}
      >
        <Copy className="size-3.5 shrink-0 opacity-75" />
        <span className="flex-1 truncate">{t('Copy File')}</span>
        <span className="text-[10.5px] opacity-55">{mac ? '⌘C' : 'Ctrl+C'}</span>
      </button>
      <button
        type="button"
        role="menuitem"
        className={ITEM_CLS}
        onClick={() => {
          onClose()
          onCopyPath(result.id)
        }}
      >
        <Copy className="size-3.5 shrink-0 opacity-75" />
        <span className="flex-1 truncate">{t('Copy Path')}</span>
        <span className="text-[10.5px] opacity-55">{mac ? '⌥⌘C' : 'Alt+Ctrl+C'}</span>
      </button>
      <button
        type="button"
        role="menuitem"
        className={ITEM_CLS}
        onClick={() => {
          onClose()
          onUseScope(parentOfPath(result.path))
        }}
      >
        <FolderSearch className="size-3.5 shrink-0 opacity-75" />
        <span className="flex-1 truncate">{t('Use Parent Folder as Scope')}</span>
      </button>

      {((openWithList && openWithList.length > 0) || mac) && (
        <>
          <div className="my-1 h-px bg-black/[0.08] dark:bg-white/[0.12]" />
          <div className="px-2.5 pt-0.5 pb-1 text-[10.5px] font-medium opacity-55 select-none">
            {t('Open With')}
          </div>
          {openWithList && openWithList.length > 0 && (
            <div className="max-h-[150px] overflow-y-auto">
              {openWithList.map((app) => (
                <button
                  key={app.path}
                  type="button"
                  role="menuitem"
                  className={ITEM_CLS}
                  onClick={() => {
                    onClose()
                    appApi.openWithApp(result.id, app.path).catch((err) => {
                      toast.error(String(err))
                    })
                  }}
                >
                  <AppWindow className="size-3.5 shrink-0 opacity-75" />
                  <span className="truncate">
                    {app.isDefault ? t('%@ (default)', app.name) : app.name}
                  </span>
                </button>
              ))}
            </div>
          )}
          {mac && (
            <button
              type="button"
              role="menuitem"
              className={ITEM_CLS}
              onClick={() => {
                onClose()
                appApi.chooseOpenWithApp(result.id).catch((err) => {
                  toast.error(String(err))
                })
              }}
            >
              <Ellipsis className="size-3.5 shrink-0 opacity-75" />
              <span className="truncate">{t('Other…')}</span>
            </button>
          )}
        </>
      )}
    </div>
  )
}
