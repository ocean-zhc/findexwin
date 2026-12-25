import { describe, expect, it } from 'vitest'
import {
  createImeState,
  endComposition,
  handleInputChange,
  isEnterBlockedByIme,
  isEscapeBlockedByIme,
  shouldApplySnapshot,
  startComposition,
  syncExternalQuery,
  updateComposition,
} from '@/lib/ime'

describe('IME composition guard', () => {
  it('holds backend commits while CJK composition is active and commits once on compositionend', () => {
    let state = createImeState('')
    const started = startComposition(state)
    expect(started.shouldCancelInFlight).toBe(true)
    state = started.state
    expect(state.composing).toBe(true)

    // Preedit updates displayValue synchronously without emitting query commits
    state = updateComposition(state, 'zhongw')
    expect(state.displayValue).toBe('zhongw')
    expect(state.committedValue).toBe('')

    const midInput = handleInputChange(state, {
      value: 'zhongwen',
      isComposing: true,
    })
    expect(midInput.commitQuery).toBeNull()
    expect(midInput.state.displayValue).toBe('zhongwen')
    state = midInput.state

    // End composition with final CJK characters
    const ended = endComposition(state, '中文')
    expect(ended.commitQuery).toBe('中文')
    expect(ended.state.composing).toBe(false)
    state = ended.state

    // Duplicate trailing input event from WKWebView/Chromium must not re-dispatch
    const trailing = handleInputChange(state, { value: '中文', isComposing: false })
    expect(trailing.commitQuery).toBeNull()
  })

  it('blocks Enter and Escape during IME preedit (including keyCode 229)', () => {
    expect(isEnterBlockedByIme({ key: 'Enter', isComposing: true }, false)).toBe(true)
    expect(isEnterBlockedByIme({ key: 'Enter', keyCode: 229 }, false)).toBe(true)
    expect(isEnterBlockedByIme({ key: 'Enter' }, true)).toBe(true)
    expect(isEnterBlockedByIme({ key: 'Enter' }, false)).toBe(false)

    expect(isEscapeBlockedByIme({ key: 'Escape', isComposing: true }, false)).toBe(true)
    expect(isEscapeBlockedByIme({ key: 'Escape', keyCode: 229 }, false)).toBe(true)
    expect(isEscapeBlockedByIme({ key: 'Escape' }, true)).toBe(true)
    expect(isEscapeBlockedByIme({ key: 'Escape' }, false)).toBe(false)
  })

  it('prevents stale snapshots and external sync from overwriting preedit or newer generations', () => {
    const composing = startComposition(createImeState('a')).state
    const syncedWhileComposing = syncExternalQuery(updateComposition(composing, '你好'), 'a')
    expect(syncedWhileComposing.displayValue).toBe('你好')

    expect(shouldApplySnapshot(5, 4, false)).toBe(false)
    expect(shouldApplySnapshot(5, 5, true)).toBe(false)
    expect(shouldApplySnapshot(5, 5, false)).toBe(true)
  })

  it('rejects stale same-generation IPC returns with older revisions', () => {
    expect(shouldApplySnapshot(6, 6, false, 11, 10)).toBe(false)
    expect(shouldApplySnapshot(6, 6, false, 11, 11)).toBe(true)
    expect(shouldApplySnapshot(6, 6, false, 11, 12)).toBe(true)
    expect(shouldApplySnapshot(6, 7, false, 11, 0)).toBe(true)
  })

  it('clears active composition immediately when clear droplet is pressed', () => {
    let state = startComposition(createImeState('a')).state
    state = updateComposition(state, 'nihon')
    const cleared = handleInputChange(state, {
      value: '',
      isComposing: false,
      reason: 'clear-press',
    })
    expect(cleared.state.composing).toBe(false)
    expect(cleared.state.displayValue).toBe('')
    expect(cleared.commitQuery).toBe('')
  })
})
