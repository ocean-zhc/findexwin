import { lazy, Suspense, useEffect, useMemo, useState } from 'react'
import { ErrorBoundary } from '@/components/ErrorBoundary'
import { I18nProvider } from '@/i18n'
import { appApi, isMacHost, isTauriRuntime } from '@/lib/tauri'
import {
  applyAppearanceToDocument,
  applyThemeToDocument,
  installWebGLFallbackWatcher,
  type ResolvedTheme,
} from '@/lib/theme'
import type { AppearanceStyle, Language, ThemeMode } from '@/lib/types'

const GlassToaster = lazy(() =>
  import('@/components/liquid-glass/glass-toast').then((m) => ({
    default: m.GlassToaster,
  })),
)
const SearchPanel = lazy(() =>
  import('@/views/SearchPanel').then((m) => ({ default: m.SearchPanel })),
)
const SearchWindow = lazy(() =>
  import('@/views/SearchWindow').then((m) => ({ default: m.SearchWindow })),
)
const SettingsView = lazy(() =>
  import('@/views/SettingsView').then((m) => ({ default: m.SettingsView })),
)
const SetupView = lazy(() =>
  import('@/views/SetupView').then((m) => ({ default: m.SetupView })),
)
const TrayMenuView = lazy(() =>
  import('@/views/TrayMenuView').then((m) => ({ default: m.TrayMenuView })),
)

type ViewKind = 'window' | 'panel' | 'tray' | 'settings' | 'setup' | 'code-folders'

function parseViewParam(): ViewKind {
  const raw = new URLSearchParams(window.location.search).get('view')
  if (
    raw === 'panel' ||
    raw === 'tray' ||
    raw === 'settings' ||
    raw === 'setup' ||
    raw === 'code-folders'
  ) {
    return raw
  }
  return 'window'
}

function parseLangOverride(): Language | null {
  const raw = new URLSearchParams(window.location.search).get('lang')
  if (raw === 'en' || raw === 'zh-Hans') return raw
  return null
}

function parseThemeOverride(): ThemeMode | null {
  const raw = new URLSearchParams(window.location.search).get('theme')
  if (raw === 'system' || raw === 'light' || raw === 'dark') return raw
  return null
}

function parseAppearanceOverride(): AppearanceStyle | null {
  const raw = new URLSearchParams(window.location.search).get('appearance')
  if (
    raw === 'liquid-glass-clear' ||
    raw === 'liquid-glass' ||
    raw === 'frosted-clear' ||
    raw === 'frosted'
  ) {
    return raw
  }
  return null
}

function isValidAppearance(value: unknown): value is AppearanceStyle {
  return (
    value === 'liquid-glass-clear' ||
    value === 'liquid-glass' ||
    value === 'frosted-clear' ||
    value === 'frosted'
  )
}

export default function App() {
  const view = useMemo(parseViewParam, [])
  const langOverride = useMemo(parseLangOverride, [])
  const themeOverride = useMemo(parseThemeOverride, [])
  const appearanceOverride = useMemo(parseAppearanceOverride, [])

  const [persistedLang, setPersistedLang] = useState<Language>('en')
  const [persistedTheme, setPersistedTheme] = useState<ThemeMode>('system')
  const [persistedAppearance, setPersistedAppearance] =
    useState<AppearanceStyle>('liquid-glass')

  const activeLang: Language = langOverride ?? persistedLang
  const activeThemeMode: ThemeMode = themeOverride ?? persistedTheme
  const activeAppearance: AppearanceStyle = appearanceOverride ?? persistedAppearance
  const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>(() =>
    applyThemeToDocument(activeThemeMode),
  )

  useEffect(() => {
    document.documentElement.dataset.view = view
    document.documentElement.dataset.nativeGlass =
      isTauriRuntime() && isMacHost() ? 'true' : 'false'
  }, [view])

  useEffect(() => {
    applyAppearanceToDocument(activeAppearance)
  }, [activeAppearance])

  useEffect(() => {
    return installWebGLFallbackWatcher()
  }, [])

  useEffect(() => {
    setResolvedTheme(applyThemeToDocument(activeThemeMode))
    if (
      activeThemeMode !== 'system' ||
      typeof window === 'undefined' ||
      typeof window.matchMedia !== 'function'
    ) {
      return
    }
    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    const onChange = () => setResolvedTheme(applyThemeToDocument('system'))
    mq.addEventListener('change', onChange)
    return () => mq.removeEventListener('change', onChange)
  }, [activeThemeMode])

  useEffect(() => {
    if (!isTauriRuntime()) return
    let active = true
    const load =
      view === 'tray'
        ? appApi.trayMenuState().then((info) => ({
            language: info.language,
            theme: info.theme,
            appearance: info.appearance,
          }))
        : view === 'settings'
          ? appApi.settingsInfo().then((info) => ({
              language: info.language,
              theme: info.theme,
              appearance: info.appearance,
            }))
          : appApi.windowInfo().then((info) => ({
              language: info.language,
              theme: info.theme,
              appearance: info.appearance,
            }))

    load
      .then(({ language, theme, appearance }) => {
        if (!active) return
        if (language === 'en' || language === 'zh-Hans') {
          setPersistedLang(language)
        }
        if (theme === 'system' || theme === 'light' || theme === 'dark') {
          setPersistedTheme(theme)
        }
        if (isValidAppearance(appearance)) {
          setPersistedAppearance(appearance)
        }
      })
      .catch(() => {})

    let unlisten: (() => void) | null = null
    let unlistenTray: (() => void) | null = null
    appApi
      .onSettingsChanged((payload) => {
        if (!active) return
        if (payload.language === 'en' || payload.language === 'zh-Hans') {
          setPersistedLang(payload.language)
        }
        if (
          payload.theme === 'system' ||
          payload.theme === 'light' ||
          payload.theme === 'dark'
        ) {
          setPersistedTheme(payload.theme)
        }
        if (isValidAppearance(payload.appearance)) {
          setPersistedAppearance(payload.appearance)
        }
      })
      .then((fn) => {
        if (!active) fn()
        else unlisten = fn
      })

    if (view === 'tray') {
      appApi
        .onTrayShown((payload) => {
          if (!active) return
          if (payload.language === 'en' || payload.language === 'zh-Hans') {
            setPersistedLang(payload.language)
          }
          if (
            payload.theme === 'system' ||
            payload.theme === 'light' ||
            payload.theme === 'dark'
          ) {
            setPersistedTheme(payload.theme)
          }
          if (isValidAppearance(payload.appearance)) {
            setPersistedAppearance(payload.appearance)
          }
        })
        .then((fn) => {
          if (!active) fn()
          else unlistenTray = fn
        })
    }

    return () => {
      active = false
      if (unlisten) unlisten()
      if (unlistenTray) unlistenTray()
    }
  }, [view])

  return (
    <I18nProvider lang={activeLang}>
      <ErrorBoundary>
        <Suspense fallback={null}>
          {view === 'panel' && (
            <SearchPanel
              resolvedTheme={resolvedTheme}
              appearance={activeAppearance}
            />
          )}
          {view === 'tray' && (
            <TrayMenuView
              resolvedTheme={resolvedTheme}
              appearance={activeAppearance}
            />
          )}
          {view === 'settings' && (
            <SettingsView
              resolvedTheme={resolvedTheme}
              language={activeLang}
              themeMode={activeThemeMode}
              appearance={activeAppearance}
              onLanguageChange={setPersistedLang}
              onThemeChange={setPersistedTheme}
              onAppearanceChange={setPersistedAppearance}
            />
          )}
          {(view === 'setup' || view === 'code-folders') && (
            <SetupView
              codeMode={view === 'code-folders'}
              resolvedTheme={resolvedTheme}
              appearance={activeAppearance}
            />
          )}
          {view === 'window' && (
            <SearchWindow
              resolvedTheme={resolvedTheme}
              language={activeLang}
              themeMode={activeThemeMode}
              appearance={activeAppearance}
              onLanguageChange={setPersistedLang}
              onThemeChange={setPersistedTheme}
              onAppearanceChange={setPersistedAppearance}
            />
          )}
          {view !== 'tray' && <GlassToaster side="bottom" align="end" />}
        </Suspense>
      </ErrorBoundary>
    </I18nProvider>
  )
}
