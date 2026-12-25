export function shortcutKeyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3)
  if (/^Digit\d$/.test(code)) return code.slice(5)
  if (/^F\d{1,2}$/.test(code)) return code
  const names: Record<string, string> = {
    Space: 'Space',
    ArrowUp: 'Up',
    ArrowDown: 'Down',
    ArrowLeft: 'Left',
    ArrowRight: 'Right',
    Enter: 'Enter',
    Tab: 'Tab',
    Backspace: 'Backspace',
    Delete: 'Delete',
    Home: 'Home',
    End: 'End',
    PageUp: 'PageUp',
    PageDown: 'PageDown',
    Insert: 'Insert',
    Backquote: 'Backquote',
    Minus: 'Minus',
    Equal: 'Equal',
    Comma: 'Comma',
    Period: 'Period',
    Slash: 'Slash',
    Semicolon: 'Semicolon',
    Quote: 'Quote',
    BracketLeft: 'BracketLeft',
    BracketRight: 'BracketRight',
    Backslash: 'Backslash',
  }
  return names[code] ?? null
}

export function splitHotkeyCaps(hotkey: string): string[] {
  const trimmed = (hotkey || '').trim()
  if (!trimmed) return []
  if (trimmed.includes('+')) {
    return trimmed
      .split('+')
      .map((s) => s.trim())
      .filter(Boolean)
  }
  const caps: string[] = []
  let rest = trimmed
  for (const sym of ['⌃', '⌥', '⇧', '⌘']) {
    if (rest.includes(sym)) {
      caps.push(sym)
      rest = rest.replaceAll(sym, '')
    }
  }
  if (rest.trim()) caps.push(rest.trim())
  return caps
}
