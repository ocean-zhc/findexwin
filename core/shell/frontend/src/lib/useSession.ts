import { useCallback, useEffect, useRef, useState } from 'react'
import {
  createImeState,
  endComposition,
  handleInputChange,
  shouldApplySnapshot,
  startComposition,
  syncExternalQuery,
  updateComposition,
  type ImeState,
} from './ime'
import { sessionApi } from './tauri'
import {
  DEFAULT_FILTERS,
  type DiskIndexFilters,
  type MatchSource,
  type ResultKind,
  type SearchMode,
  type SessionSnapshot,
  type SurfaceKind,
} from './types'

const EMPTY_SNAPSHOT: SessionSnapshot = {
  generation: 0,
  revision: 0,
  query: '',
  mode: 'automatic',
  filters: { ...DEFAULT_FILTERS },
  kindFilter: null,
  sourceFilter: null,
  selection: null,
  navigated: false,
  showWeaker: false,
  hasMore: false,
  weakerCount: 0,
  searching: false,
  partial: false,
  contentPending: 0,
  tookUs: null,
  error: null,
  encoder: '',
  hasFolders: false,
  hasCode: false,
  recentSearches: [],
  results: [],
  diskIndexStatus: {
    entries: null,
    dirs: null,
    indexBytes: null,
    contentDocs: null,
    contentSegments: null,
    contentBytes: null,
    contentPending: null,
    fullDiskAccess: null,
    appFullDiskAccess: null,
    statusError: null,
    checkingStatus: false,
    helperPath: null,
    indexDir: null,
  },
}

export function useSession(surface: SurfaceKind) {
  const [snapshot, setSnapshot] = useState<SessionSnapshot>(EMPTY_SNAPSHOT)
  const [ime, setIme] = useState<ImeState>(() => createImeState(''))
  const imeRef = useRef(ime)
  imeRef.current = ime

  const backendGenRef = useRef(0)
  const backendRevRef = useRef(0)

  const applySnapshot = useCallback((next: SessionSnapshot) => {
    const nextRev = next.revision ?? 0
    if (
      !shouldApplySnapshot(
        backendGenRef.current,
        next.generation,
        imeRef.current.composing,
        backendRevRef.current,
        nextRev,
      )
    ) {
      return
    }
    if (next.generation > backendGenRef.current) {
      backendGenRef.current = next.generation
      backendRevRef.current = nextRev
    } else {
      backendRevRef.current = Math.max(backendRevRef.current, nextRev)
    }
    setSnapshot(next)
    setIme((prev) => syncExternalQuery(prev, next.query))
  }, [])

  useEffect(() => {
    let active = true
    let unlisten: (() => void) | null = null

    sessionApi.onSessionState((next) => {
      if (active) applySnapshot(next)
    }).then((fn) => {
      if (!active) {
        fn()
      } else {
        unlisten = fn
      }
    })

    sessionApi.registerSurface(surface).then((initial) => {
      if (!active) return
      applySnapshot(initial)
    }).catch(() => {})

    return () => {
      active = false
      if (unlisten) unlisten()
      sessionApi.unregisterSurface(surface).catch(() => {})
    }
  }, [applySnapshot, surface])

  const onCompositionStart = useCallback(() => {
    const res = startComposition(imeRef.current)
    imeRef.current = res.state
    setIme(res.state)
    if (res.shouldCancelInFlight) {
      sessionApi.cancelComposition().then((gen) => {
        if (gen > backendGenRef.current) {
          backendGenRef.current = gen
          backendRevRef.current = 0
        }
      }).catch(() => {})
    }
  }, [])

  const onCompositionUpdate = useCallback((text: string) => {
    const next = updateComposition(imeRef.current, text)
    imeRef.current = next
    setIme(next)
  }, [])

  const onInputValueChange = useCallback(
    (value: string, nativeIsComposing?: boolean, reason?: string) => {
      const res = handleInputChange(imeRef.current, {
        value,
        isComposing: nativeIsComposing,
        reason,
      })
      imeRef.current = res.state
      setIme(res.state)
      if (res.commitQuery !== null) {
        sessionApi.setQuery(res.commitQuery).then(applySnapshot).catch(() => {})
      }
    },
    [applySnapshot],
  )

  const onCompositionEnd = useCallback(
    (committedText: string) => {
      const res = endComposition(imeRef.current, committedText)
      imeRef.current = res.state
      setIme(res.state)
      if (res.commitQuery !== null) {
        sessionApi.setQuery(res.commitQuery).then(applySnapshot).catch(() => {})
      }
    },
    [applySnapshot],
  )

  const commitQuery = useCallback(
    (query: string) => {
      const nextIme: ImeState = {
        ...imeRef.current,
        composing: false,
        displayValue: query,
        committedValue: query,
        generation: imeRef.current.generation + 1,
        pendingCommit: null,
      }
      imeRef.current = nextIme
      setIme(nextIme)
      return sessionApi.setQuery(query).then(applySnapshot)
    },
    [applySnapshot],
  )

  return {
    snapshot,
    inputValue: ime.displayValue,
    composing: ime.composing,
    onCompositionStart,
    onCompositionUpdate,
    onInputValueChange,
    onCompositionEnd,
    commitQuery,
    setMode: useCallback(
      (mode: SearchMode) => sessionApi.setMode(mode).then(applySnapshot),
      [applySnapshot],
    ),
    setFilters: useCallback(
      (filters: DiskIndexFilters) => sessionApi.setFilters(filters).then(applySnapshot),
      [applySnapshot],
    ),
    setKindFilter: useCallback(
      (kind: ResultKind | null) => {
        setSnapshot((prev) =>
          prev.kindFilter === kind ? prev : { ...prev, kindFilter: kind },
        )
        return sessionApi.setKindFilter(kind).then(applySnapshot)
      },
      [applySnapshot],
    ),
    setSourceFilter: useCallback(
      (source: MatchSource | null) => sessionApi.setSourceFilter(source).then(applySnapshot),
      [applySnapshot],
    ),
    selectResult: useCallback(
      (id: string | null, navigated: boolean) => sessionApi.select(id, navigated).then(applySnapshot),
      [applySnapshot],
    ),
    moveSelection: useCallback(
      (delta: number) => sessionApi.move(delta).then(applySnapshot),
      [applySnapshot],
    ),
    toggleWeaker: useCallback(
      () => sessionApi.toggleWeaker().then(applySnapshot),
      [applySnapshot],
    ),
    loadMore: useCallback(() => sessionApi.loadMore(), []),
    refresh: useCallback(
      () => sessionApi.refresh().then(applySnapshot),
      [applySnapshot],
    ),
    openResult: useCallback(
      (id: string, line: number | null = null) => sessionApi.openResult(id, line),
      [],
    ),
    revealResult: useCallback(
      (id: string) => sessionApi.revealResult(id),
      [],
    ),
    copyResult: useCallback(
      (id: string, pathOnly: boolean) => sessionApi.copyResult(id, pathOnly),
      [],
    ),
    removeRecent: useCallback(
      (text: string) => sessionApi.removeRecent(text).then(applySnapshot),
      [applySnapshot],
    ),
    clearRecents: useCallback(
      () => sessionApi.clearRecents().then(applySnapshot),
      [applySnapshot],
    ),
    refreshDiskIndexStatus: useCallback(() => sessionApi.refreshDiskIndexStatus(), []),
    restartDiskIndex: useCallback(() => sessionApi.restartDiskIndex(), []),
  }
}
