import { describe, expect, it } from 'vitest'
import {
  APPEARANCE_STYLES,
  glassButtonGroupPropsFor,
  glassButtonPropsFor,
  glassCardClassFor,
  glassCardPropsFor,
  glassDialogPropsFor,
  glassPopoverCardPropsFor,
  glassPopoverTriggerPropsFor,
  glassTabPillPropsFor,
  glassTabsClassFor,
  nativeFloatingGlassClassFor,
  searchInputPropsFor,
  trayGlassCardClassFor,
  trayShellClassFor,
  type ResolvedTheme,
} from '@/lib/theme'

const THEMES: readonly ResolvedTheme[] = ['light', 'dark']

function splitCssShadows(value: string): string[] {
  const parts: string[] = []
  let depth = 0
  let start = 0
  for (let i = 0; i < value.length; i += 1) {
    const ch = value[i]
    if (ch === '(') depth += 1
    else if (ch === ')') depth -= 1
    else if (ch === ',' && depth === 0) {
      parts.push(value.slice(start, i))
      start = i + 1
    }
  }
  parts.push(value.slice(start))
  return parts.map((p) => p.trim()).filter(Boolean)
}

describe('liquid glass theme optics across all layers', () => {
  it('never emits bg-gradient-* classes on non-floating WebGL2 host elements', () => {
    for (const appearance of APPEARANCE_STYLES) {
      for (const theme of THEMES) {
        const classes = [
          glassCardPropsFor(appearance, theme, false).className,
          searchInputPropsFor(appearance, theme).className,
          glassButtonPropsFor(appearance, theme).className,
          glassButtonGroupPropsFor(appearance, theme).className,
          glassPopoverTriggerPropsFor(appearance, theme).className,
          glassPopoverCardPropsFor(appearance, theme).className,
        ]
        for (const cls of classes) {
          expect(cls, `${appearance}/${theme}`).not.toMatch(/\bbg-gradient-/)
        }
      }
    }
  })

  it('uses sculpted bendMode edge optics with inner >= 0.3 on clear-glass layers', () => {
    for (const appearance of APPEARANCE_STYLES) {
      for (const theme of THEMES) {
        const card = glassCardPropsFor(appearance, theme, false)
        const popoverCard = glassPopoverCardPropsFor(appearance, theme)
        const dialog = glassDialogPropsFor(appearance, theme)
        const tabPill = glassTabPillPropsFor(appearance, theme)
        const input = searchInputPropsFor(appearance, theme)
        const trigger = glassPopoverTriggerPropsFor(appearance, theme)

        for (const cfg of [card, popoverCard, dialog, tabPill]) {
          expect(cfg.optics?.bendMode).toBe('edge')
          expect(cfg.optics?.inner).toBeGreaterThanOrEqual(0.3)
        }
        expect(card.optics?.bevel).toBeLessThanOrEqual(0.35)
        if (input.material === 'clear') {
          expect(input.optics?.bendMode).toBe('edge')
          expect(input.optics?.inner).toBeGreaterThanOrEqual(0.3)
        }
        if (trigger.material === 'clear') {
          expect(trigger.optics?.bendMode).toBe('edge')
          expect(trigger.optics?.inner).toBeGreaterThanOrEqual(0.3)
        }
      }
    }
  })

  it('maintains progressive tint and blur ordering across all 4 appearances', () => {
    for (const theme of THEMES) {
      const fns = [
        (a: (typeof APPEARANCE_STYLES)[number]) => glassCardPropsFor(a, theme, false),
        (a: (typeof APPEARANCE_STYLES)[number]) => glassPopoverCardPropsFor(a, theme),
        (a: (typeof APPEARANCE_STYLES)[number]) => glassDialogPropsFor(a, theme),
        (a: (typeof APPEARANCE_STYLES)[number]) => glassTabPillPropsFor(a, theme),
      ]
      for (const fn of fns) {
        const seq = APPEARANCE_STYLES.map((a) => fn(a))
        for (let i = 1; i < seq.length; i += 1) {
          expect(seq[i]!.tint!).toBeGreaterThan(seq[i - 1]!.tint!)
          expect(seq[i]!.blur!).toBeGreaterThan(seq[i - 1]!.blur!)
        }
      }
    }
  })

  it('keeps opaque dark highlight colors for GlassLens RGB sampling', () => {
    for (const appearance of APPEARANCE_STYLES) {
      const { highlightClassName } = glassTabsClassFor(appearance)
      expect(highlightClassName).toMatch(/\bbg-white\b/)
      expect(highlightClassName).toMatch(/\bdark:bg-\[#[0-9a-fA-F]{6}\](?!\/)/)
    }
  })

  it('emits only inset shadows and no outer border on native floating window roots', () => {
    for (const appearance of APPEARANCE_STYLES) {
      for (const cls of [
        nativeFloatingGlassClassFor(appearance),
        glassCardClassFor(appearance, true),
        trayShellClassFor(appearance),
      ]) {
        expect(cls, appearance).not.toMatch(/\bborder\b/)
        for (const match of cls.matchAll(/shadow-\[([^\]]+)\]/g)) {
          for (const part of splitCssShadows(match[1]!)) {
            expect(part, `${appearance}: ${part}`).toMatch(/^inset_/)
          }
        }
      }
      const cardCls = trayGlassCardClassFor(appearance)
      expect(cardCls, appearance).toContain('tray-glass-card')
      expect(cardCls, appearance).toContain('dark:')
    }
  })
})
