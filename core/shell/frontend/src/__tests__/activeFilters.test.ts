import { describe, expect, it } from 'vitest'
import { translate } from '@/i18n'
import { buildActiveFilterChips } from '@/lib/activeFilters'
import { DEFAULT_FILTERS } from '@/lib/types'

describe('buildActiveFilterChips', () => {
  it('returns empty list for default automatic search with no filters', () => {
    const chips = buildActiveFilterChips(
      'automatic',
      DEFAULT_FILTERS,
      null,
      'en',
      (k, ...a) => translate('en', k, ...a),
    )
    expect(chips).toEqual([])
  })

  it('produces removable chips for mode, source, scope, mtime, git, and toggles', () => {
    const chips = buildActiveFilterChips(
      'meaning',
      {
        ...DEFAULT_FILTERS,
        scope: '/Users/demo/Documents',
        mtime: '<7d',
        ext: 'md',
        git: 'modified',
        boost: false,
        hideIgnored: true,
      },
      'content',
      'zh-Hans',
      (k, ...a) => translate('zh-Hans', k, ...a),
    )
    expect(chips.map((c) => c.id)).toEqual([
      'mode',
      'source',
      'scope',
      'ext',
      'mtime',
      'git',
      'boost',
      'hideIgnored',
    ])
    expect(chips.find((c) => c.id === 'scope')?.label).toBe('Documents')
    expect(chips.find((c) => c.id === 'mtime')?.label).toBe('7 天内')
    expect(chips.find((c) => c.id === 'ext')?.label).toBe('.md')
  })
})
