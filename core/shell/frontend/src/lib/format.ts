import type { Language } from './types'

export interface HighlightSegment {
  text: string
  matched: boolean
}

export function highlightUtf16Ranges(
  text: string,
  rangesUtf16: readonly [number, number][],
): HighlightSegment[] {
  if (!text) return []
  if (!rangesUtf16.length) return [{ text, matched: false }]

  const len = text.length
  const sorted = rangesUtf16
    .map(([start, end]): [number, number] => [
      Math.max(0, Math.min(len, start)),
      Math.max(0, Math.min(len, end)),
    ])
    .filter(([start, end]) => end > start)
    .sort((a, b) => a[0] - b[0] || a[1] - b[1])

  if (!sorted.length) return [{ text, matched: false }]

  const merged: [number, number][] = []
  for (const [start, end] of sorted) {
    const prev = merged[merged.length - 1]
    if (prev && start <= prev[1]) {
      prev[1] = Math.max(prev[1], end)
    } else {
      merged.push([start, end])
    }
  }

  const out: HighlightSegment[] = []
  let cursor = 0
  for (const [start, end] of merged) {
    if (start > cursor) {
      out.push({ text: text.slice(cursor, start), matched: false })
    }
    out.push({ text: text.slice(start, end), matched: true })
    cursor = end
  }
  if (cursor < len) {
    out.push({ text: text.slice(cursor), matched: false })
  }
  return out
}

export function formatBytes(bytes: number | null | undefined, lang: Language = 'en'): string {
  if (bytes == null || !Number.isFinite(bytes) || bytes < 0) return ''
  if (bytes < 1024) return `${Math.round(bytes)} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let value = bytes / 1024
  let unitIndex = 0
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024
    unitIndex += 1
  }
  const decimals = value >= 100 ? 0 : value >= 10 ? 1 : 2
  const num = new Intl.NumberFormat(lang === 'zh-Hans' ? 'zh-CN' : 'en-US', {
    maximumFractionDigits: decimals,
  }).format(value)
  return `${num} ${units[unitIndex]}`
}

export function formatCount(value: number | null | undefined, lang: Language = 'en'): string {
  if (value == null || !Number.isFinite(value)) return '0'
  return new Intl.NumberFormat(lang === 'zh-Hans' ? 'zh-CN' : 'en-US').format(value)
}

export function formatDurationMs(tookUs: number | null | undefined): string {
  if (tookUs == null || !Number.isFinite(tookUs)) return ''
  return `${(tookUs / 1000).toFixed(2)}`
}

export function formatTimeSeconds(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0) return '0:00'
  const total = Math.floor(seconds)
  const hrs = Math.floor(total / 3600)
  const mins = Math.floor((total % 3600) / 60)
  const secs = total % 60
  if (hrs > 0) {
    return `${hrs}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`
  }
  return `${mins}:${String(secs).padStart(2, '0')}`
}

export function formatModified(
  unixSeconds: number | null | undefined,
  lang: Language = 'en',
  nowMs = Date.now(),
): string {
  if (!unixSeconds || !Number.isFinite(unixSeconds)) return ''
  const dateMs = unixSeconds * 1000
  const diffSec = Math.round((dateMs - nowMs) / 1000)
  const absSec = Math.abs(diffSec)
  const locale = lang === 'zh-Hans' ? 'zh-CN' : 'en-US'

  try {
    if (absSec < 7 * 86400 && typeof Intl !== 'undefined' && Intl.RelativeTimeFormat) {
      const rtf = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
      if (absSec < 60) return rtf.format(diffSec, 'second')
      if (absSec < 3600) return rtf.format(Math.round(diffSec / 60), 'minute')
      if (absSec < 86400) return rtf.format(Math.round(diffSec / 3600), 'hour')
      return rtf.format(Math.round(diffSec / 86400), 'day')
    }
    return new Intl.DateTimeFormat(locale, {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    }).format(new Date(dateMs))
  } catch {
    return new Date(dateMs).toISOString().slice(0, 10)
  }
}

export function basenameOf(filePath: string): string {
  const clean = filePath.replace(/[/\\]+$/, '')
  const idx = Math.max(clean.lastIndexOf('/'), clean.lastIndexOf('\\'))
  return idx >= 0 ? clean.slice(idx + 1) : clean
}

export function formatLicenseDate(iso: string, lang: Language = 'en'): string {
  if (!iso) return ''
  const parsed = new Date(iso)
  if (Number.isNaN(parsed.getTime())) return iso.slice(0, 10)
  if (lang === 'zh-Hans') {
    return `${parsed.getFullYear()}年${parsed.getMonth() + 1}月${parsed.getDate()}日`
  }
  try {
    return new Intl.DateTimeFormat('en-US', {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    }).format(parsed)
  } catch {
    return iso.slice(0, 10)
  }
}

export function formatTrialRemaining(secs: number, lang: Language = 'en'): string {
  if (!Number.isFinite(secs) || secs <= 0) {
    return lang === 'zh-Hans' ? '已过期' : 'Expired'
  }
  if (secs >= 86400) {
    const days = Math.floor(secs / 86400)
    const hours = Math.floor((secs % 86400) / 3600)
    if (hours > 0) {
      return lang === 'zh-Hans' ? `剩余 ${days} 天 ${hours} 小时` : `${days}d ${hours}h left`
    }
    return lang === 'zh-Hans' ? `剩余 ${days} 天` : `${days}d left`
  }
  if (secs >= 3600) {
    const hours = Math.ceil(secs / 3600)
    return lang === 'zh-Hans' ? `剩余 ${hours} 小时` : `${hours}h left`
  }
  return lang === 'zh-Hans' ? '不足 1 小时' : '< 1h left'
}
