import { describe, expect, it } from 'vitest'
import {
  basenameOf,
  formatBytes,
  formatLicenseDate,
  formatTimeSeconds,
  formatTrialRemaining,
  highlightUtf16Ranges,
} from '@/lib/format'

describe('format helpers', () => {
  it('highlights ASCII, CJK, and emoji UTF-16 ranges accurately', () => {
    // '🔍' is 2 UTF-16 code units; '中' is 1 UTF-16 code unit
    const text = '🔍hello中文world'
    const emojiLen = '🔍'.length
    expect(emojiLen).toBe(2)

    const segments = highlightUtf16Ranges(text, [
      [2, 7], // "hello"
      [7, 9], // "中文"
    ])
    expect(segments).toEqual([
      { text: '🔍', matched: false },
      { text: 'hello中文', matched: true },
      { text: 'world', matched: false },
    ])
  })

  it('merges overlapping ranges and clamps bounds', () => {
    const segs = highlightUtf16Ranges('abcdef', [
      [-2, 3],
      [2, 5],
      [99, 120],
    ])
    expect(segs).toEqual([
      { text: 'abcde', matched: true },
      { text: 'f', matched: false },
    ])
  })

  it('formats bytes and durations', () => {
    expect(formatBytes(512, 'en')).toBe('512 B')
    expect(formatBytes(1024 * 1536, 'en')).toBe('1.5 MB')
    expect(formatTimeSeconds(65)).toBe('1:05')
    expect(formatTimeSeconds(3661)).toBe('1:01:01')
    expect(basenameOf('/Users/demo/Documents/notes.md')).toBe('notes.md')
  })

  it('adjusts shifted ranges correctly after trimming leading whitespace', () => {
    const raw = '    if let Some(rank) = disk_index_rank {'
    const trimmed = raw.trimStart()
    const lead = raw.length - trimmed.length
    const start = raw.indexOf('disk_index_rank')
    const end = start + 'disk_index_rank'.length
    const segs = highlightUtf16Ranges(trimmed, [[start - lead, end - lead]])
    expect(segs.find((s) => s.matched)?.text).toBe('disk_index_rank')
  })

  it('formats license activation date and trial remaining countdown', () => {
    const sampleIso = new Date(2026, 11, 16, 12, 0, 0).toISOString()
    expect(formatLicenseDate(sampleIso, 'zh-Hans')).toBe('2026年12月16日')
    expect(formatLicenseDate(sampleIso, 'en')).toContain('2026')
    expect(formatTrialRemaining(3 * 86400, 'zh-Hans')).toBe('剩余 3 天')
    expect(formatTrialRemaining(3 * 86400, 'en')).toBe('3d left')
    expect(formatTrialRemaining(2 * 86400 + 7 * 3600, 'zh-Hans')).toBe('剩余 2 天 7 小时')
    expect(formatTrialRemaining(2 * 86400 + 7 * 3600, 'en')).toBe('2d 7h left')
    expect(formatTrialRemaining(5 * 3600, 'zh-Hans')).toBe('剩余 5 小时')
    expect(formatTrialRemaining(1800, 'zh-Hans')).toBe('不足 1 小时')
    expect(formatTrialRemaining(0, 'en')).toBe('Expired')
  })
})
