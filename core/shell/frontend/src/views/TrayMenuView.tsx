import {
  ArrowUpCircle,
  FolderPlus,
  KeyRound,
  LayoutGrid,
  Pause,
  Play,
  Power,
  RefreshCw,
  Search,
  Settings,
} from 'lucide-react'
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { appApi, isMacHost, isTauriRuntime } from '@/lib/tauri'
import {
  trayGlassCardClassFor,
  trayShellClassFor,
  type ResolvedTheme,
} from '@/lib/theme'
import type { AppearanceStyle, TrayMenuState } from '@/lib/types'

type TrayActionId =
  | 'search'
  | 'open'
  | 'folders'
  | 'index'
  | 'pause'
  | 'license'
  | 'settings'
  | 'update'
  | 'quit'

const ROW_ITEM_CLS =
  'flex h-[34px] w-full items-center gap-2.5 rounded-[13px] px-2.5 text-left text-[13px] font-medium outline-none select-none transition-[background-color,box-shadow,transform] duration-120 focus-visible:ring-2 focus-visible:ring-[#007aff]/60'

function MenuActionButton({
  icon,
  label,
  shortcut,
  disabled = false,
  destructive = false,
  onActivate,
}: {
  icon: ReactNode
  label: string
  shortcut?: string
  disabled?: boolean
  destructive?: boolean
  onActivate: () => void
}) {
  return (
    <button
      type="button"
      role="menuitem"
      aria-disabled={disabled ? 'true' : undefined}
      onClick={() => {
        if (!disabled) onActivate()
      }}
      className={`${ROW_ITEM_CLS} ${
        disabled
          ? 'cursor-not-allowed opacity-40'
          : destructive
            ? 'cursor-pointer text-neutral-900 hover:bg-red-500/14 hover:text-red-600 focus-visible:bg-red-500/14 focus-visible:text-red-600 active:scale-[0.985] dark:text-white/95 dark:hover:bg-red-400/18 dark:hover:text-red-300 dark:focus-visible:bg-red-400/18 dark:focus-visible:text-red-300'
            : 'cursor-pointer text-neutral-900 hover:bg-white/55 hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] focus-visible:bg-white/55 active:scale-[0.985] dark:text-white/95 dark:hover:bg-white/[0.11] dark:hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.18)] dark:focus-visible:bg-white/[0.11]'
      }`}
    >
      <span
        aria-hidden="true"
        className="grid size-4 shrink-0 place-items-center opacity-80 [&_svg]:size-4"
      >
        {icon}
      </span>
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {shortcut && (
        <span
          aria-hidden="true"
          className="ml-auto shrink-0 rounded-md bg-white/50 px-1.5 py-0.5 font-sans text-[10px] font-medium tracking-wide text-neutral-700 ring-1 ring-inset ring-black/[0.06] dark:bg-white/[0.10] dark:text-white/80 dark:ring-white/[0.14]"
        >
          {shortcut}
        </span>
      )}
    </button>
  )
}

export function TrayMenuView({
  resolvedTheme = 'light',
  appearance = 'liquid-glass',
}: {
  resolvedTheme?: ResolvedTheme
  appearance?: AppearanceStyle
}) {
  const { t } = useI18n()
  const [state, setState] = useState<TrayMenuState>({})
  const containerRef = useRef<HTMLDivElement>(null)
  const menuRef = useRef<HTMLDivElement>(null)
  const useNativeGlass = isTauriRuntime() && isMacHost()
  const shellCls = trayShellClassFor(appearance)
  const cardCls = trayGlassCardClassFor(appearance)

  useEffect(() => {
    let active = true
    appApi
      .trayMenuState()
      .then((initial) => {
        if (active) setState(initial)
      })
      .catch(() => {})

    let unlistenState: (() => void) | null = null
    let unlistenShown: (() => void) | null = null
    appApi
      .onState((payload) => {
        if (!active) return
        setState((prev) => ({ ...prev, ...(payload as TrayMenuState) }))
      })
      .then((fn) => {
        if (active) unlistenState = fn
        else fn()
      })
    appApi
      .onTrayShown((payload) => {
        if (!active) return
        setState(payload)
      })
      .then((fn) => {
        if (active) unlistenShown = fn
        else fn()
      })

    return () => {
      active = false
      if (unlistenState) unlistenState()
      if (unlistenShown) unlistenShown()
    }
  }, [])

  useEffect(() => {
    const el = containerRef.current
    if (!el) return
    const syncHeight = () => {
      const rect = el.getBoundingClientRect()
      if (rect.height > 0) {
        appApi.setTrayMenuHeight(Math.ceil(rect.height)).catch(() => {})
      }
    }
    syncHeight()
    const observer = new ResizeObserver(syncHeight)
    observer.observe(el)
    return () => observer.disconnect()
  }, [state.progress, state.updateMenu?.text, state.line])

  useEffect(() => {
    const onWindowKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        appApi.hideTrayMenu().catch(() => {})
      }
    }
    window.addEventListener('keydown', onWindowKeyDown)
    return () => window.removeEventListener('keydown', onWindowKeyDown)
  }, [])

  const trigger = (action: TrayActionId) => {
    appApi.trayAction(action).catch(() => {})
  }

  const handleMenuKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const menuEl = menuRef.current
    if (!menuEl) return
    const enabledItems = Array.from(
      menuEl.querySelectorAll<HTMLButtonElement>('button[role="menuitem"]'),
    ).filter((btn) => btn.getAttribute('aria-disabled') !== 'true')
    if (!enabledItems.length) return

    const currentIdx = enabledItems.indexOf(document.activeElement as HTMLButtonElement)
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      const next = enabledItems[(currentIdx + 1 + enabledItems.length) % enabledItems.length]
      next?.focus()
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      const prev =
        enabledItems[
          currentIdx <= 0 ? enabledItems.length - 1 : currentIdx - 1
        ]
      prev?.focus()
    } else if (event.key === 'Home') {
      event.preventDefault()
      enabledItems[0]?.focus()
    } else if (event.key === 'End') {
      event.preventDefault()
      enabledItems[enabledItems.length - 1]?.focus()
    }
  }

  const hasFolders = state.hasFolders ?? true
  const paused = Boolean(state.paused)
  const busy = Boolean(state.busy)
  const activity = state.activity ?? 'idle'
  const progressPct =
    typeof state.progress === 'number'
      ? Math.max(0, Math.min(100, Math.round(state.progress * 100)))
      : null
  const isActiveWork =
    activity === 'indexing' ||
    activity === 'syncing' ||
    activity === 'finishing' ||
    state.model?.state === 'downloading'
  const statusDotCls =
    activity === 'failed'
      ? 'bg-red-500 shadow-[0_0_8px_rgba(239,68,68,0.65)]'
      : paused
        ? 'bg-amber-500 shadow-[0_0_8px_rgba(245,158,11,0.65)]'
        : isActiveWork
          ? 'bg-[#007aff] shadow-[0_0_8px_rgba(0,122,255,0.75)] animate-pulse'
          : hasFolders
            ? 'bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.65)]'
            : 'bg-neutral-400'
  const statusLine = state.line || t('Starting…')
  const badgeText =
    progressPct != null
      ? `${progressPct}%`
      : paused
        ? t('Paused')
        : isActiveWork
          ? t('Indexing')
          : null

  const shortcutLabel = state.hotkey || (isMacHost() ? '⇧⌘Space' : 'Ctrl+Shift+Space')
  const settingsShortcut = isMacHost() ? '⌘,' : 'Ctrl+,'

  const menuContent = (
    <>
      {/* Module 1: Hero Status Glass Card */}
      <div
        data-tray-status=""
        className={`rounded-[20px] px-3.5 py-3 ${cardCls}`}
      >
        <div className="flex items-center gap-3">
          <img
            src="/findex-app-icon.png"
            alt="Findex"
            className="size-10 shrink-0 rounded-[12px] shadow-[0_3px_10px_rgba(0,0,0,0.22)] ring-1 ring-white/25"
          />
          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold tracking-wide text-neutral-600 dark:text-white/60">
                Findex
              </span>
              {badgeText && (
                <span className="shrink-0 rounded-full bg-white/55 px-1.5 py-0.5 text-[10px] font-semibold tabular-nums text-neutral-700 ring-1 ring-inset ring-black/[0.06] dark:bg-white/[0.14] dark:text-white/90 dark:ring-white/[0.16]">
                  {badgeText}
                </span>
              )}
            </div>
            <div className="mt-0.5 flex items-center gap-2">
              <span
                aria-hidden="true"
                className={`size-2 shrink-0 rounded-full ${statusDotCls}`}
              />
              <span className="min-w-0 flex-1 truncate text-[13.5px] font-semibold tracking-tight text-neutral-900 dark:text-white">
                {statusLine}
              </span>
            </div>
          </div>
        </div>

        {progressPct != null && (
          <div className="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-black/[0.09] dark:bg-white/[0.14]">
            <div
              className="h-full rounded-full bg-gradient-to-r from-[#007aff] to-[#38bdf8] transition-[width] duration-200"
              style={{ width: `${progressPct}%` }}
            />
          </div>
        )}
      </div>

      {/* Menu modules (keyboard-navigable radiogroup/menu list) */}
      <div
        ref={menuRef}
        role="menu"
        aria-label="Findex"
        onKeyDown={handleMenuKeyDown}
        className="flex flex-col gap-2"
      >
        {state.updateMenu?.text && (
          <div className={`rounded-[16px] p-1 ${cardCls}`}>
            <MenuActionButton
              icon={<ArrowUpCircle />}
              label={state.updateMenu.text}
              disabled={!state.updateMenu.enabled}
              onActivate={() => trigger('update')}
            />
          </div>
        )}

        {/* Module 2: Unified Quick Search Split Glass Card (8:2) */}
        <div className={`flex items-stretch gap-1 rounded-[18px] p-1.5 ${cardCls}`}>
          <button
            type="button"
            role="menuitem"
            onClick={() => trigger('search')}
            className="group flex flex-1 min-w-0 cursor-pointer items-center gap-2.5 rounded-[13px] px-2.5 py-2.5 text-left outline-none select-none transition-[background-color,box-shadow,transform] duration-150 hover:bg-white/55 hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] focus-visible:ring-2 focus-visible:ring-[#007aff]/65 active:scale-[0.985] dark:hover:bg-white/[0.11] dark:hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]"
          >
            <span
              aria-hidden="true"
              className="grid size-8 shrink-0 place-items-center rounded-[10px] bg-[#007aff]/15 text-[#0066e0] ring-1 ring-inset ring-[#007aff]/20 dark:bg-[#38bdf8]/20 dark:text-[#7dd3fc] dark:ring-[#7dd3fc]/25"
            >
              <Search className="size-4" />
            </span>
            <div className="min-w-0 flex-1">
              <div className="truncate text-[13px] font-semibold tracking-tight text-neutral-900 dark:text-white">
                {t('Quick Search')}
              </div>
              <div className="mt-0.5 truncate text-[10px] font-medium text-neutral-600/90 dark:text-white/60">
                {shortcutLabel}
              </div>
            </div>
          </button>

          <span
            aria-hidden="true"
            className="my-1.5 w-px shrink-0 bg-black/[0.08] dark:bg-white/[0.14]"
          />

          <button
            type="button"
            role="menuitem"
            onClick={() => trigger('open')}
            title={`${t('Open Full Window')} (${isMacHost() ? '⌘O' : 'Ctrl+O'})`}
            aria-label={t('Open Full Window')}
            className="group flex w-[74px] shrink-0 cursor-pointer flex-col items-center justify-center gap-0.5 rounded-[13px] px-1.5 py-1.5 text-center outline-none select-none transition-[background-color,box-shadow,transform] duration-150 hover:bg-white/55 hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] focus-visible:ring-2 focus-visible:ring-[#007aff]/65 active:scale-[0.985] dark:hover:bg-white/[0.11] dark:hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]"
          >
            <span
              aria-hidden="true"
              className="grid size-6 shrink-0 place-items-center rounded-[8px] bg-indigo-500/14 text-indigo-600 ring-1 ring-inset ring-indigo-500/18 dark:bg-indigo-400/20 dark:text-indigo-200 dark:ring-indigo-300/24"
            >
              <LayoutGrid className="size-3.5" />
            </span>
            <span className="max-w-full truncate text-[10.5px] font-medium text-neutral-800 dark:text-white/85">
              {t('Window')}
            </span>
          </button>
        </div>

        {/* Module 3: Index Controls Modular Glass Card */}
        <div className={`flex flex-col gap-0.5 rounded-[20px] p-1.5 ${cardCls}`}>
          <MenuActionButton
            icon={<FolderPlus />}
            label={t('Choose Folders…')}
            onActivate={() => trigger('folders')}
          />
          <MenuActionButton
            icon={<RefreshCw className={isActiveWork ? 'animate-spin' : ''} />}
            label={t('Index Now')}
            disabled={!hasFolders || busy}
            onActivate={() => trigger('index')}
          />
          <MenuActionButton
            icon={paused ? <Play /> : <Pause />}
            label={paused ? t('Resume Indexing') : t('Pause Indexing')}
            disabled={!hasFolders}
            onActivate={() => trigger('pause')}
          />
          <MenuActionButton
            icon={<KeyRound />}
            label={t('License')}
            shortcut={
              state.license?.state === 'active'
                ? t('Activated')
                : state.license?.state === 'trial'
                  ? t('Trial')
                  : state.license?.state === 'expired'
                    ? t('Expired')
                    : undefined
            }
            onActivate={() => trigger('license')}
          />
        </div>

        {/* Module 4: Bottom Capsule Utility Bar */}
        <div className={`flex items-center gap-1 rounded-full p-1 ${cardCls}`}>
          <button
            type="button"
            role="menuitem"
            onClick={() => trigger('settings')}
            className="flex h-[32px] min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-full px-3 text-left text-[12.5px] font-medium text-neutral-900 outline-none select-none transition-[background-color,box-shadow,transform] duration-120 hover:bg-white/55 hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] focus-visible:ring-2 focus-visible:ring-[#007aff]/60 active:scale-[0.98] dark:text-white/95 dark:hover:bg-white/[0.12] dark:hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]"
          >
            <Settings aria-hidden="true" className="size-3.5 shrink-0 opacity-80" />
            <span className="min-w-0 flex-1 truncate">{t('Settings…')}</span>
            <span
              aria-hidden="true"
              className="shrink-0 rounded-full bg-white/55 px-1.5 py-0.5 font-sans text-[10px] font-medium text-neutral-700 ring-1 ring-inset ring-black/[0.06] dark:bg-white/[0.10] dark:text-white/75 dark:ring-white/[0.14]"
            >
              {settingsShortcut}
            </span>
          </button>

          <span
            aria-hidden="true"
            className="h-4 w-px shrink-0 bg-black/[0.09] dark:bg-white/[0.16]"
          />

          <button
            type="button"
            role="menuitem"
            onClick={() => trigger('quit')}
            className="flex h-[32px] shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-3 text-[12.5px] font-medium text-neutral-800 outline-none select-none transition-[background-color,color,transform] duration-120 hover:bg-red-500/14 hover:text-red-600 focus-visible:ring-2 focus-visible:ring-red-500/50 active:scale-[0.98] dark:text-white/90 dark:hover:bg-red-400/18 dark:hover:text-red-300"
          >
            <Power aria-hidden="true" className="size-3.5 shrink-0 opacity-80" />
            <span className="whitespace-nowrap">{t('Quit Findex')}</span>
          </button>
        </div>
      </div>
    </>
  )

  if (useNativeGlass) {
    return (
      <div
        ref={containerRef}
        data-tray-menu=""
        className={`flex w-[304px] flex-col gap-2 overflow-hidden rounded-[26px] p-2.5 ring-1 ring-inset select-none ${shellCls}`}
      >
        {menuContent}
      </div>
    )
  }

  // Non-native browser preview uses a realistic scenic wallpaper backdrop so Light & Dark glass translucency can be inspected directly
  const previewBackdropStyle =
    resolvedTheme === 'dark'
      ? {
          backgroundImage:
            'radial-gradient(60% 55% at 18% 12%, rgba(56, 128, 255, 0.42) 0%, transparent 68%), radial-gradient(50% 52% at 84% 26%, rgba(168, 85, 247, 0.34) 0%, transparent 66%), radial-gradient(55% 48% at 52% 92%, rgba(20, 184, 166, 0.28) 0%, transparent 68%), linear-gradient(155deg, #101726 0%, #1b2235 48%, #0e1320 100%)',
        }
      : {
          backgroundImage:
            'radial-gradient(58% 50% at 18% 14%, rgba(96, 165, 250, 0.42) 0%, transparent 70%), radial-gradient(52% 48% at 82% 24%, rgba(217, 179, 130, 0.44) 0%, transparent 68%), radial-gradient(56% 48% at 54% 92%, rgba(110, 231, 183, 0.34) 0%, transparent 72%), linear-gradient(155deg, #d7e3f4 0%, #eae4d8 52%, #cfdbe9 100%)',
        }

  return (
    <div
      style={previewBackdropStyle}
      className="flex min-h-screen w-full items-start justify-center p-6 select-none"
    >
      <div
        ref={containerRef}
        data-tray-menu=""
        className={`flex w-[304px] flex-col gap-2 overflow-hidden rounded-[26px] p-2.5 ring-1 ring-inset shadow-[0_24px_60px_rgba(15,23,42,0.22)] dark:shadow-[0_24px_64px_rgba(0,0,0,0.55)] ${shellCls}`}
      >
        {menuContent}
      </div>
    </div>
  )
}
