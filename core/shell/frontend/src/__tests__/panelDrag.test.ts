import { describe, expect, it } from 'vitest'
import {
  PANEL_DRAG_HANDLE_SELECTOR,
  PANEL_NON_DRAG_SELECTOR,
  canDragPanelFromTarget,
  canDragWindowHeaderFromTarget,
  type DragTargetLike,
} from '@/lib/panelDrag'

function makeNode(matches: string[], parent?: DragTargetLike): DragTargetLike {
  const selectorSet = new Set(matches)
  return {
    closest(selector: string) {
      const tokens = selector.split(',').map((s) => s.trim())
      if (tokens.some((token) => selectorSet.has(token))) return this
      return parent?.closest ? parent.closest(selector) : null
    },
    parentElement: parent ?? null,
  }
}

describe('canDragPanelFromTarget', () => {
  it('returns true for outer panel frame, drag footer, text nodes inside footer, and search icon handle inside input shell', () => {
    const outerFrame = makeNode([])
    expect(canDragPanelFromTarget(outerFrame)).toBe(true)

    const footer = makeNode([PANEL_DRAG_HANDLE_SELECTOR])
    expect(canDragPanelFromTarget(footer)).toBe(true)

    const footerTextNode: DragTargetLike = { parentElement: footer }
    expect(canDragPanelFromTarget(footerTextNode)).toBe(true)

    const inputShell = makeNode(['[data-panel-input-shell]'])
    const searchIconHandle = makeNode([PANEL_DRAG_HANDLE_SELECTOR], inputShell)
    const searchSvg = makeNode([], searchIconHandle)
    expect(canDragPanelFromTarget(searchIconHandle)).toBe(true)
    expect(canDragPanelFromTarget(searchSvg)).toBe(true)
  })

  it('returns false for interactive controls, input shell padding, results list, dialogs, and null', () => {
    expect(canDragPanelFromTarget(null)).toBe(false)

    const inputShell = makeNode(['[data-panel-input-shell]'])
    expect(canDragPanelFromTarget(inputShell)).toBe(false)

    const input = makeNode(['input'], inputShell)
    expect(canDragPanelFromTarget(input)).toBe(false)

    const clearButton = makeNode(['button', '[data-glass-drop]'], inputShell)
    expect(canDragPanelFromTarget(clearButton)).toBe(false)

    const listbox = makeNode(['[role="listbox"]'])
    expect(canDragPanelFromTarget(listbox)).toBe(false)

    const resultRow = makeNode(['[role="option"]', '[data-result-row]'], listbox)
    expect(canDragPanelFromTarget(resultRow)).toBe(false)

    const dialog = makeNode(['[role="dialog"]'])
    expect(canDragPanelFromTarget(dialog)).toBe(false)

    expect(PANEL_NON_DRAG_SELECTOR).not.toContain('[data-glass-host]')
  })
})

describe('canDragWindowHeaderFromTarget', () => {
  it('allows dragging from title text, app icon, and header whitespace', () => {
    const header = makeNode([])
    const title = makeNode([], header)
    const icon = makeNode([], header)
    const titleTextNode: DragTargetLike = { parentElement: title }

    expect(canDragWindowHeaderFromTarget(header)).toBe(true)
    expect(canDragWindowHeaderFromTarget(title)).toBe(true)
    expect(canDragWindowHeaderFromTarget(icon)).toBe(true)
    expect(canDragWindowHeaderFromTarget(titleTextNode)).toBe(true)
  })

  it('blocks dragging from interactive header controls and null', () => {
    expect(canDragWindowHeaderFromTarget(null)).toBe(false)
    expect(canDragWindowHeaderFromTarget(makeNode(['button']))).toBe(false)
    expect(canDragWindowHeaderFromTarget(makeNode(['input']))).toBe(false)
    expect(canDragWindowHeaderFromTarget(makeNode(['[role="radio"]']))).toBe(false)
    expect(canDragWindowHeaderFromTarget(makeNode(['[role="tab"]']))).toBe(false)
    expect(canDragWindowHeaderFromTarget(makeNode(['[role="combobox"]']))).toBe(false)
    expect(canDragWindowHeaderFromTarget(makeNode(['[data-glass-drop]']))).toBe(false)
  })
})
