export interface SpacePreviewOptions {
  key: string
  metaKey: boolean
  ctrlKey: boolean
  altKey: boolean
  composing: boolean
  isIme: boolean
  hasSelection: boolean
  inTextInput: boolean
  inSearchInput: boolean
  navigated: boolean
  quickPreviewOpen: boolean
}

export function shouldSpaceTriggerPreview(opts: SpacePreviewOptions): boolean {
  if (opts.key !== ' ') return false
  if (opts.metaKey || opts.ctrlKey || opts.altKey) return false
  if (opts.composing || opts.isIme) return false
  if (!opts.hasSelection) return false
  if (!opts.inTextInput) return true
  return opts.inSearchInput && (opts.navigated || opts.quickPreviewOpen)
}

export interface EscapeCloseOverlayOptions {
  defaultPrevented: boolean
  composing: boolean
  isIme: boolean
  hasOpenPopup: boolean
  recordingHotkey?: boolean
}

export function canEscapeCloseOverlay(opts: EscapeCloseOverlayOptions): boolean {
  if (opts.defaultPrevented) return false
  if (opts.composing || opts.isIme) return false
  if (opts.hasOpenPopup) return false
  if (opts.recordingHotkey) return false
  return true
}
