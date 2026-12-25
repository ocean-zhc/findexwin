import { basenameOf } from './format'
import { DEFAULT_FILTERS, type DiskIndexFilters, type Language, type MatchSource, type SearchMode } from './types'

export type TranslateFn = (key: string, ...args: Array<string | number>) => string

export interface ActiveFilterChip {
  id: string
  label: string
  clear:
    | { kind: 'mode' }
    | { kind: 'source' }
    | { kind: 'filter'; patch: Partial<DiskIndexFilters> }
}

const MODE_LABEL_KEYS: Record<Exclude<SearchMode, 'automatic'>, string> = {
  meaning: 'Meaning',
  names: 'Names',
  content: 'Content',
  regex: 'Regex',
  symbols: 'Symbols',
  query: 'Query',
  recent: 'Recent',
}

const SOURCE_LABEL_KEYS: Record<MatchSource, string> = {
  meaning: 'Meaning',
  name: 'Name',
  content: 'Content',
  symbol: 'Symbol',
  recent: 'Recent',
}

const TYPE_LABEL_KEYS: Record<string, string> = {
  image: 'Images',
  doc: 'Documents',
  code: 'Code',
  video: 'Video',
  audio: 'Audio',
  archive: 'Archive',
  font: 'Font',
}

const GIT_LABEL_KEYS: Record<string, string> = {
  modified: 'Git status: modified',
  staged: 'Git status: staged',
  untracked: 'Git status: untracked',
  tracked: 'Git status: tracked',
  conflict: 'Git status: conflict',
  clean: 'Git status: clean',
  ignored: 'Git status: ignored',
}

function mtimeLabel(value: string, lang: Language): string {
  const isZh = lang === 'zh-Hans'
  switch (value) {
    case '<1d':
      return isZh ? '24 小时内' : '< 24 h'
    case '<7d':
      return isZh ? '7 天内' : '< 7 d'
    case '<30d':
      return isZh ? '30 天内' : '< 30 d'
    case '<1y':
      return isZh ? '1 年内' : '< 1 y'
    default:
      return value
  }
}

export function buildActiveFilterChips(
  mode: SearchMode,
  filters: DiskIndexFilters,
  sourceFilter: MatchSource | null,
  lang: Language,
  t: TranslateFn,
): ActiveFilterChip[] {
  const chips: ActiveFilterChip[] = []

  if (mode !== 'automatic') {
    chips.push({
      id: 'mode',
      label: `${t(MODE_LABEL_KEYS[mode])}`,
      clear: { kind: 'mode' },
    })
  }
  if (sourceFilter) {
    chips.push({
      id: 'source',
      label: `${t('Matched by')}: ${t(SOURCE_LABEL_KEYS[sourceFilter])}`,
      clear: { kind: 'source' },
    })
  }
  if (filters.scope) {
    chips.push({
      id: 'scope',
      label: basenameOf(filters.scope),
      clear: { kind: 'filter', patch: { scope: '' } },
    })
  }
  if (filters.near) {
    chips.push({
      id: 'near',
      label: `${t('Near')}: ${basenameOf(filters.near)}`,
      clear: { kind: 'filter', patch: { near: '' } },
    })
  }
  if (filters.type) {
    chips.push({
      id: 'type',
      label: t(TYPE_LABEL_KEYS[filters.type] ?? filters.type),
      clear: { kind: 'filter', patch: { type: '' } },
    })
  }
  if (filters.ext) {
    chips.push({
      id: 'ext',
      label: `.${filters.ext.replace(/^\./, '')}`,
      clear: { kind: 'filter', patch: { ext: '' } },
    })
  }
  if (filters.size) {
    chips.push({
      id: 'size',
      label: filters.size,
      clear: { kind: 'filter', patch: { size: '' } },
    })
  }
  if (filters.mtime) {
    chips.push({
      id: 'mtime',
      label: mtimeLabel(filters.mtime, lang),
      clear: { kind: 'filter', patch: { mtime: '' } },
    })
  }
  if (filters.git) {
    chips.push({
      id: 'git',
      label: t(GIT_LABEL_KEYS[filters.git] ?? filters.git),
      clear: { kind: 'filter', patch: { git: '' } },
    })
  }
  if (filters.caseMode !== 'smart') {
    chips.push({
      id: 'caseMode',
      label: `${t('Case')}: ${t(filters.caseMode === 'sensitive' ? 'Sensitive' : 'Insensitive')}`,
      clear: { kind: 'filter', patch: { caseMode: 'smart' } },
    })
  }
  if (filters.context !== DEFAULT_FILTERS.context) {
    chips.push({
      id: 'context',
      label: t('Context: %lld', filters.context),
      clear: { kind: 'filter', patch: { context: DEFAULT_FILTERS.context } },
    })
  }
  if (!filters.boost) {
    chips.push({
      id: 'boost',
      label: t('No recency boost'),
      clear: { kind: 'filter', patch: { boost: true } },
    })
  }
  if (filters.hideIgnored) {
    chips.push({
      id: 'hideIgnored',
      label: t('Hide gitignored files'),
      clear: { kind: 'filter', patch: { hideIgnored: false } },
    })
  }

  return chips
}
