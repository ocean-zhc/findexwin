import { createContext, useContext, type ReactNode } from 'react'
import type { Language } from '@/lib/types'
import { en } from './en'
import { zhHans } from './zh-Hans'

const DICTS: Record<Language, Record<string, string>> = {
  en,
  'zh-Hans': zhHans,
}

export function formatTemplate(template: string, args: unknown[]): string {
  if (!args.length) return template
  let seq = 0
  // Handle Apple positional specifiers like %1$@, %2$lld first, then sequential %@, %lld, %.Nf.
  return template
    .replace(/%(\d+)\$(@|lld|d|f)/g, (_, posStr, kind) => {
      const idx = Number(posStr) - 1
      const val = args[idx]
      if (val === undefined || val === null) return ''
      if (kind === 'f') return String(Number(val))
      return String(val)
    })
    .replace(/%(\.\d+)?(f|lld|d|@)/g, (_, prec, kind) => {
      const val = args[seq++]
      if (val === undefined || val === null) return ''
      if (kind === 'f' && prec) {
        const digits = Number(prec.slice(1))
        return Number(val).toFixed(Number.isFinite(digits) ? digits : 2)
      }
      return String(val)
    })
    .replace(/%%/g, '%')
}

export function translate(
  lang: Language,
  key: string,
  ...args: unknown[]
): string {
  const dict = DICTS[lang] ?? DICTS.en
  const raw = dict[key] ?? DICTS.en[key] ?? key
  return formatTemplate(raw, args)
}

export interface I18nContextValue {
  lang: Language
  t: (key: string, ...args: unknown[]) => string
}

const I18nContext = createContext<I18nContextValue>({
  lang: 'en',
  t: (key, ...args) => translate('en', key, ...args),
})

export function I18nProvider({
  lang,
  children,
}: {
  lang: Language
  children: ReactNode
}) {
  const value: I18nContextValue = {
    lang,
    t: (key, ...args) => translate(lang, key, ...args),
  }
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>
}

export function useI18n(): I18nContextValue {
  return useContext(I18nContext)
}
