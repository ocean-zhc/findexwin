import { describe, expect, it } from 'vitest'
import { canEscapeCloseOverlay, shouldSpaceTriggerPreview } from '@/lib/keyboard'

const BASE_SPACE = {
  key: ' ',
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  composing: false,
  isIme: false,
  hasSelection: true,
  inTextInput: true,
  inSearchInput: true,
  navigated: false,
  quickPreviewOpen: false,
}

describe('shouldSpaceTriggerPreview', () => {
  it('keeps space typing inside the search input before arrow navigation', () => {
    expect(shouldSpaceTriggerPreview(BASE_SPACE)).toBe(false)
  })

  it('opens quick preview when focused in search input after arrow navigation', () => {
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true })).toBe(true)
  })

  it('keeps space toggling preview while quick preview is already open', () => {
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, quickPreviewOpen: true })).toBe(true)
  })

  it('opens quick preview when focus is outside text inputs', () => {
    expect(
      shouldSpaceTriggerPreview({ ...BASE_SPACE, inTextInput: false, inSearchInput: false }),
    ).toBe(true)
  })

  it('never intercepts space in non-search text inputs', () => {
    expect(
      shouldSpaceTriggerPreview({
        ...BASE_SPACE,
        inTextInput: true,
        inSearchInput: false,
        navigated: true,
        quickPreviewOpen: true,
      }),
    ).toBe(false)
  })

  it('blocks space preview during IME composition, with modifiers, or without selection', () => {
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true, composing: true })).toBe(false)
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true, isIme: true })).toBe(false)
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true, metaKey: true })).toBe(false)
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true, ctrlKey: true })).toBe(false)
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true, altKey: true })).toBe(false)
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true, hasSelection: false })).toBe(false)
    expect(shouldSpaceTriggerPreview({ ...BASE_SPACE, navigated: true, key: 'a' })).toBe(false)
  })
})

describe('canEscapeCloseOverlay', () => {
  it('allows escape only when not prevented, not composing, no popup open, and not recording', () => {
    const ok = {
      defaultPrevented: false,
      composing: false,
      isIme: false,
      hasOpenPopup: false,
      recordingHotkey: false,
    }
    expect(canEscapeCloseOverlay(ok)).toBe(true)
    expect(canEscapeCloseOverlay({ ...ok, defaultPrevented: true })).toBe(false)
    expect(canEscapeCloseOverlay({ ...ok, composing: true })).toBe(false)
    expect(canEscapeCloseOverlay({ ...ok, isIme: true })).toBe(false)
    expect(canEscapeCloseOverlay({ ...ok, hasOpenPopup: true })).toBe(false)
    expect(canEscapeCloseOverlay({ ...ok, recordingHotkey: true })).toBe(false)
  })
})
