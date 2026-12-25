export interface ImeState {
  composing: boolean
  displayValue: string
  committedValue: string
  generation: number
  pendingCommit: string | null
}

export interface KeyboardLikeEvent {
  key: string
  isComposing?: boolean
  keyCode?: number
  which?: number
  nativeEvent?: {
    isComposing?: boolean
    keyCode?: number
  }
}

export interface InputChangeLikeEvent {
  value: string
  isComposing?: boolean
  reason?: string
  nativeEvent?: {
    isComposing?: boolean
    inputType?: string
  }
}

export function createImeState(initialValue = ''): ImeState {
  return {
    composing: false,
    displayValue: initialValue,
    committedValue: initialValue,
    generation: 0,
    pendingCommit: null,
  }
}

export function isImeEvent(event: KeyboardLikeEvent | undefined | null): boolean {
  if (!event) return false
  return Boolean(
    event.isComposing ||
      event.nativeEvent?.isComposing ||
      event.keyCode === 229 ||
      event.which === 229 ||
      event.nativeEvent?.keyCode === 229,
  )
}

export function isEnterBlockedByIme(
  event: KeyboardLikeEvent | undefined | null,
  composing: boolean,
): boolean {
  if (!event || event.key !== 'Enter') return false
  return composing || isImeEvent(event)
}

export function isEscapeBlockedByIme(
  event: KeyboardLikeEvent | undefined | null,
  composing: boolean,
): boolean {
  if (!event || event.key !== 'Escape') return false
  return composing || isImeEvent(event)
}

export function startComposition(state: ImeState): {
  state: ImeState
  shouldCancelInFlight: boolean
} {
  if (state.composing) {
    return { state, shouldCancelInFlight: false }
  }
  return {
    state: {
      ...state,
      composing: true,
      generation: state.generation + 1,
    },
    shouldCancelInFlight: true,
  }
}

export function updateComposition(state: ImeState, text: string): ImeState {
  return {
    ...state,
    composing: true,
    displayValue: text,
  }
}

export function handleInputChange(
  state: ImeState,
  event: InputChangeLikeEvent,
): {
  state: ImeState
  commitQuery: string | null
} {
  if (event.reason === 'clear-press') {
    return {
      state: {
        ...state,
        composing: false,
        displayValue: event.value,
        committedValue: event.value,
        generation: state.generation + 1,
        pendingCommit: null,
      },
      commitQuery: event.value,
    }
  }

  const isComposing =
    state.composing ||
    Boolean(event.isComposing || event.nativeEvent?.isComposing)

  if (isComposing) {
    return {
      state: {
        ...state,
        composing: true,
        displayValue: event.value,
      },
      commitQuery: null,
    }
  }

  // Deduplicate post-compositionend duplicate input events emitted by Chromium/WKWebView.
  if (event.value === state.committedValue && state.pendingCommit === null) {
    return {
      state: {
        ...state,
        displayValue: event.value,
      },
      commitQuery: null,
    }
  }

  return {
    state: {
      ...state,
      composing: false,
      displayValue: event.value,
      committedValue: event.value,
      generation: state.generation + 1,
      pendingCommit: null,
    },
    commitQuery: event.value,
  }
}

export function endComposition(
  state: ImeState,
  committedText: string,
): {
  state: ImeState
  commitQuery: string | null
} {
  const nextValue = committedText
  const changed = nextValue !== state.committedValue
  return {
    state: {
      ...state,
      composing: false,
      displayValue: nextValue,
      committedValue: nextValue,
      generation: changed ? state.generation + 1 : state.generation,
      pendingCommit: null,
    },
    commitQuery: changed ? nextValue : null,
  }
}

export function syncExternalQuery(state: ImeState, query: string): ImeState {
  // Never stomp active IME preedit text with an older snapshot.
  if (state.composing) return state
  if (state.displayValue === query && state.committedValue === query) return state
  return {
    ...state,
    displayValue: query,
    committedValue: query,
    pendingCommit: null,
  }
}

export function shouldApplySnapshot(
  localGeneration: number,
  snapshotGeneration: number,
  composing: boolean,
  localRevision = 0,
  snapshotRevision = 0,
): boolean {
  if (composing) return false
  if (snapshotGeneration < localGeneration) return false
  if (snapshotGeneration === localGeneration && snapshotRevision < localRevision) {
    return false
  }
  return true
}
