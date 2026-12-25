export interface DragTargetLike {
  closest?: (selector: string) => unknown
  parentElement?: DragTargetLike | null
}

export const PANEL_DRAG_HANDLE_SELECTOR = '[data-panel-drag-handle]'
export const PANEL_NON_DRAG_SELECTOR =
  'input, textarea, select, button, a, [role="option"], [role="listbox"], [role="dialog"], [data-result-row], [data-panel-input-shell], [data-glass-drop], [data-glass-popup], [data-findex-popover], [contenteditable="true"]'
export const WINDOW_HEADER_NON_DRAG_SELECTOR =
  'input, textarea, select, button, a, [role="tab"], [role="radio"], [role="button"], [role="combobox"], [role="menuitem"], [data-glass-drop], [data-glass-popup], [data-findex-popover], [contenteditable="true"]'

export function canDragPanelFromTarget(target: EventTarget | DragTargetLike | null): boolean {
  if (!target || typeof target !== 'object') return false
  const node = target as DragTargetLike
  const el = typeof node.closest === 'function' ? node : node.parentElement
  if (!el || typeof el.closest !== 'function') return false
  if (el.closest(PANEL_DRAG_HANDLE_SELECTOR)) return true
  if (el.closest(PANEL_NON_DRAG_SELECTOR)) return false
  return true
}

export function canDragWindowHeaderFromTarget(target: EventTarget | DragTargetLike | null): boolean {
  if (!target || typeof target !== 'object') return false
  const node = target as DragTargetLike
  const el = typeof node.closest === 'function' ? node : node.parentElement
  if (!el || typeof el.closest !== 'function') return false
  if (el.closest(WINDOW_HEADER_NON_DRAG_SELECTOR)) return false
  return true
}
