import type { GlassLayerProps, GlassOptics } from '@/components/liquid-glass/glass-layer'
import type { AppearanceStyle, ThemeMode } from './types'

export type ResolvedTheme = 'light' | 'dark'

export const APPEARANCE_STYLES: readonly AppearanceStyle[] = [
  'liquid-glass-clear',
  'liquid-glass',
  'frosted-clear',
  'frosted',
]

export function isFrostedAppearance(appearance: AppearanceStyle): boolean {
  return appearance === 'frosted-clear' || appearance === 'frosted'
}

export function applyAppearanceToDocument(appearance: AppearanceStyle): AppearanceStyle {
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.appearance = appearance
  }
  return appearance
}

export const DARK_CLEAR_GLASS_CARD_OPTICS: GlassOptics = {
  bendMode: 'edge',
  bevel: 0.28,
  bendDepth: 0.45,
  bendCurve: 1.6,
  frostMix: 1,
  frostEdge: 1,
  refraction: 1.2,
  dispersion: 0.2,
  light: 1.15,
  rim: 1.35,
  rimWidth: 1.15,
  fresnel: 1.6,
  inner: 0.82,
  reflection: 0.8,
  caustic: 0.65,
  mirror: 0.9,
  saturation: 1.85,
  cursorLight: true,
  shadow: 0,
  borderWidth: 1.1,
  outlineWidth: 0.75,
  dark: {
    tint: 0.28,
    tintColor: '#1f2d47',
    borderColor: '#ffffff',
    borderAlpha: 0.42,
    outlineColor: '#000000',
    outlineAlpha: 0.32,
  },
}

export const DARK_GLASS_CARD_OPTICS: GlassOptics = {
  bendMode: 'edge',
  bevel: 0.28,
  bendDepth: 0.45,
  bendCurve: 1.6,
  frostMix: 1,
  frostEdge: 1,
  refraction: 1.05,
  dispersion: 0.15,
  light: 1.0,
  rim: 1.15,
  rimWidth: 1.05,
  fresnel: 1.35,
  inner: 0.7,
  reflection: 0.68,
  caustic: 0.52,
  mirror: 0.75,
  saturation: 1.7,
  cursorLight: true,
  shadow: 0,
  borderWidth: 1.0,
  outlineWidth: 0.75,
  dark: {
    tint: 0.44,
    tintColor: '#1b263c',
    borderColor: '#ffffff',
    borderAlpha: 0.32,
    outlineColor: '#000000',
    outlineAlpha: 0.35,
  },
}

export const LIGHT_CLEAR_GLASS_CARD_OPTICS: GlassOptics = {
  bendMode: 'edge',
  bevel: 0.28,
  bendDepth: 0.45,
  bendCurve: 1.6,
  frostMix: 1,
  frostEdge: 1,
  refraction: 1.15,
  dispersion: 0.18,
  light: 1.0,
  rim: 1.05,
  rimWidth: 1.1,
  fresnel: 1.15,
  inner: 0.85,
  reflection: 0.82,
  caustic: 0.65,
  mirror: 0.85,
  saturation: 1.75,
  cursorLight: true,
  shadow: 0,
  borderColor: '#ffffff',
  borderAlpha: 0.65,
  borderWidth: 1.0,
  outlineColor: '#0f172a',
  outlineAlpha: 0.08,
  outlineWidth: 0.6,
}

export const LIGHT_GLASS_CARD_OPTICS: GlassOptics = {
  bendMode: 'edge',
  bevel: 0.28,
  bendDepth: 0.45,
  bendCurve: 1.6,
  frostMix: 1,
  frostEdge: 1,
  refraction: 1.0,
  dispersion: 0.14,
  light: 0.92,
  rim: 0.92,
  rimWidth: 1.05,
  fresnel: 1.0,
  inner: 0.72,
  reflection: 0.7,
  caustic: 0.55,
  mirror: 0.72,
  saturation: 1.65,
  cursorLight: true,
  shadow: 0,
  borderColor: '#ffffff',
  borderAlpha: 0.55,
  borderWidth: 0.95,
  outlineColor: '#0f172a',
  outlineAlpha: 0.08,
  outlineWidth: 0.6,
}

export const LIGHT_SEARCH_INPUT_OPTICS: GlassOptics = {
  bendMode: 'edge',
  refraction: 1.05,
  dispersion: 0.16,
  light: 0.95,
  rim: 0.95,
  fresnel: 1.0,
  inner: 0.78,
  reflection: 0.78,
  caustic: 0.68,
  mirror: 0.78,
  saturation: 1.7,
  cursorLight: true,
  shadow: 1.1,
  shadowSoftness: 2.2,
  shadowOffset: 1.1,
  shadowFlush: true,
  outlineColor: '#0f172a',
  outlineAlpha: 0.09,
  outlineWidth: 0.75,
}

export const LIGHT_CLEAR_SEARCH_INPUT_OPTICS: GlassOptics = {
  bendMode: 'edge',
  refraction: 1.2,
  dispersion: 0.22,
  light: 1.0,
  rim: 1.05,
  fresnel: 1.1,
  inner: 0.88,
  reflection: 0.88,
  caustic: 0.78,
  mirror: 0.9,
  saturation: 1.8,
  cursorLight: true,
  shadow: 1.15,
  shadowSoftness: 2.2,
  shadowOffset: 1.1,
  shadowFlush: true,
  outlineColor: '#0f172a',
  outlineAlpha: 0.08,
  outlineWidth: 0.7,
}

export const DARK_CLEAR_SEARCH_INPUT_OPTICS: GlassOptics = {
  bendMode: 'edge',
  refraction: 1.25,
  dispersion: 0.25,
  light: 1.15,
  rim: 1.35,
  rimWidth: 1.15,
  fresnel: 1.65,
  inner: 0.78,
  reflection: 0.78,
  caustic: 0.72,
  mirror: 0.95,
  saturation: 1.9,
  cursorLight: true,
  shadow: 0.9,
  shadowSoftness: 1.8,
  shadowOffset: 0.9,
  shadowFlush: true,
  dark: {
    tint: 0.24,
    tintColor: '#263552',
    borderColor: '#ffffff',
    borderAlpha: 0.28,
    outlineColor: '#000000',
    outlineAlpha: 0.34,
  },
}

export const DARK_SEARCH_INPUT_OPTICS: GlassOptics = {
  bendMode: 'edge',
  refraction: 1.1,
  dispersion: 0.18,
  light: 1.08,
  rim: 1.2,
  rimWidth: 1.1,
  fresnel: 1.45,
  inner: 0.68,
  reflection: 0.68,
  caustic: 0.6,
  mirror: 0.8,
  saturation: 1.8,
  cursorLight: true,
  shadow: 0.9,
  shadowSoftness: 1.8,
  shadowOffset: 0.9,
  shadowFlush: true,
  dark: {
    tint: 0.38,
    tintColor: '#212e48',
    borderColor: '#ffffff',
    borderAlpha: 0.22,
    outlineColor: '#000000',
    outlineAlpha: 0.36,
  },
}

export function nativeFloatingGlassClassFor(appearance: AppearanceStyle): string {
  switch (appearance) {
    case 'liquid-glass-clear':
      return 'bg-white/[0.22] ring-white/75 shadow-[inset_0_1px_0_rgba(255,255,255,0.88)] dark:bg-[#141c2e]/[0.52] dark:ring-white/[0.32] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.36)]'
    case 'liquid-glass':
      return 'bg-white/[0.26] ring-white/65 shadow-[inset_0_1px_0_rgba(255,255,255,0.80)] dark:bg-[#111726]/[0.62] dark:ring-white/[0.26] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.28)]'
    case 'frosted-clear':
      return 'bg-white/[0.28] ring-black/[0.08] backdrop-blur-xl dark:bg-[#191f2d]/[0.44] dark:ring-white/[0.14]'
    case 'frosted':
      return 'bg-white/[0.58] ring-black/[0.10] backdrop-blur-2xl dark:bg-[#171c27]/[0.72] dark:ring-white/[0.12]'
  }
}

export function trayShellClassFor(appearance: AppearanceStyle): string {
  switch (appearance) {
    case 'liquid-glass-clear':
      return 'bg-white/[0.04] ring-white/55 shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] dark:bg-[#0d1322]/[0.16] dark:ring-white/[0.22] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.32)]'
    case 'liquid-glass':
      return 'bg-white/[0.10] ring-white/55 shadow-[inset_0_1px_0_rgba(255,255,255,0.72)] dark:bg-[#0e1424]/[0.28] dark:ring-white/[0.20] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.28)]'
    case 'frosted-clear':
      return 'bg-white/[0.24] ring-black/[0.08] backdrop-blur-xl dark:bg-[#191f2d]/[0.40] dark:ring-white/[0.14]'
    case 'frosted':
      return 'bg-white/[0.54] ring-black/[0.10] backdrop-blur-2xl dark:bg-[#171c27]/[0.68] dark:ring-white/[0.12]'
  }
}

export function trayGlassCardClassFor(appearance: AppearanceStyle): string {
  switch (appearance) {
    case 'liquid-glass-clear':
      return 'tray-glass-card bg-[linear-gradient(145deg,rgba(255,255,255,0.44)_0%,rgba(255,255,255,0.16)_50%,rgba(255,255,255,0.28)_100%)] backdrop-blur-md shadow-[inset_0_1px_1px_rgba(255,255,255,0.90),inset_0_-1px_1px_rgba(255,255,255,0.32),0_2px_10px_rgba(15,23,42,0.06)] dark:bg-[linear-gradient(145deg,rgba(255,255,255,0.15)_0%,rgba(255,255,255,0.05)_50%,rgba(148,184,255,0.10)_100%)] dark:shadow-[inset_0_1px_1px_rgba(255,255,255,0.34),inset_0_-1px_1px_rgba(255,255,255,0.08),0_4px_16px_rgba(0,0,0,0.30)]'
    case 'liquid-glass':
      return 'tray-glass-card bg-[linear-gradient(145deg,rgba(255,255,255,0.56)_0%,rgba(255,255,255,0.26)_50%,rgba(255,255,255,0.38)_100%)] backdrop-blur-md shadow-[inset_0_1px_1px_rgba(255,255,255,0.92),inset_0_-1px_1px_rgba(255,255,255,0.38),0_2px_10px_rgba(15,23,42,0.07)] dark:bg-[linear-gradient(145deg,rgba(255,255,255,0.14)_0%,rgba(255,255,255,0.06)_50%,rgba(130,168,255,0.09)_100%)] dark:shadow-[inset_0_1px_1px_rgba(255,255,255,0.30),inset_0_-1px_1px_rgba(255,255,255,0.08),0_4px_16px_rgba(0,0,0,0.32)]'
    case 'frosted-clear':
      return 'tray-glass-card bg-white/[0.48] backdrop-blur-lg ring-1 ring-inset ring-black/[0.05] shadow-[inset_0_1px_0_rgba(255,255,255,0.75),0_1px_4px_rgba(15,23,42,0.04)] dark:bg-white/[0.08] dark:ring-white/[0.10] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.16),0_2px_10px_rgba(0,0,0,0.24)]'
    case 'frosted':
      return 'tray-glass-card bg-white/[0.72] backdrop-blur-xl ring-1 ring-inset ring-black/[0.06] shadow-[inset_0_1px_0_rgba(255,255,255,0.85),0_1px_3px_rgba(15,23,42,0.05)] dark:bg-white/[0.10] dark:ring-white/[0.11] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.14),0_2px_10px_rgba(0,0,0,0.28)]'
  }
}

export function glassCardClassFor(
  appearance: AppearanceStyle,
  floatingWindowRoot: boolean,
): string {
  if (floatingWindowRoot) {
    return `ring-1 ring-inset ${nativeFloatingGlassClassFor(appearance)}`
  }
  switch (appearance) {
    case 'liquid-glass-clear':
    case 'liquid-glass':
      return ''
    case 'frosted-clear':
      return 'bg-gradient-to-b from-white/[0.44] to-white/[0.36] backdrop-blur-xl border border-black/[0.08] shadow-[0_8px_24px_rgba(15,23,42,0.06)] dark:from-[#1f2534]/[0.50] dark:to-[#171c28]/[0.44] dark:border-white/[0.13] dark:shadow-[0_8px_28px_rgba(0,0,0,0.28)]'
    case 'frosted':
      return 'bg-gradient-to-b from-white/[0.80] to-white/[0.72] backdrop-blur-2xl border border-black/[0.09] shadow-[0_10px_28px_rgba(15,23,42,0.08)] dark:from-[#1b202c]/[0.82] dark:to-[#151a24]/[0.76] dark:border-white/[0.11] dark:shadow-[0_10px_30px_rgba(0,0,0,0.34)]'
  }
}

export function glassCardPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
  floatingWindowRoot = false,
): {
  material: NonNullable<GlassLayerProps['material']>
  tint?: number
  blur?: number
  optics?: GlassOptics
  className: string
} {
  if (floatingWindowRoot) {
    return {
      material: 'tinted',
      className: glassCardClassFor(appearance, true),
    }
  }
  const dark = resolvedTheme === 'dark'
  if (appearance === 'liquid-glass-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.28 : 0.38,
      blur: dark ? 3.2 : 2.5,
      optics: dark ? DARK_CLEAR_GLASS_CARD_OPTICS : LIGHT_CLEAR_GLASS_CARD_OPTICS,
      className: '',
    }
  }
  if (appearance === 'liquid-glass') {
    return {
      material: 'clear',
      tint: dark ? 0.44 : 0.56,
      blur: dark ? 5.5 : 5.0,
      optics: dark ? DARK_GLASS_CARD_OPTICS : LIGHT_GLASS_CARD_OPTICS,
      className: '',
    }
  }
  if (appearance === 'frosted-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.58 : 0.66,
      blur: 10,
      optics: {
        bendMode: 'edge',
        bevel: 0.28,
        bendDepth: 0.45,
        bendCurve: 1.6,
        frostMix: 1,
        frostEdge: 1,
        refraction: 0.65,
        dispersion: 0.05,
        light: 0.55,
        rim: 0.7,
        fresnel: 0.7,
        inner: 0.45,
        reflection: 0.45,
        caustic: 0.25,
        mirror: 0.3,
        saturation: 1.45,
        cursorLight: false,
        shadow: 0,
        borderColor: '#ffffff',
        borderAlpha: 0.45,
        borderWidth: 0.9,
        outlineColor: '#0f172a',
        outlineAlpha: 0.08,
        outlineWidth: 0.6,
        dark: {
          tint: 0.58,
          tintColor: '#1e2536',
          borderColor: '#ffffff',
          borderAlpha: 0.2,
          outlineColor: '#000000',
          outlineAlpha: 0.28,
        },
      },
      className: '',
    }
  }
  return {
    material: 'clear',
    tint: dark ? 0.78 : 0.84,
    blur: 16,
    optics: {
      bendMode: 'edge',
      bevel: 0.28,
      bendDepth: 0.45,
      bendCurve: 1.6,
      frostMix: 1,
      frostEdge: 1,
      refraction: 0.35,
      dispersion: 0,
      light: 0.35,
      rim: 0.5,
      fresnel: 0.5,
      inner: 0.32,
      reflection: 0.3,
      caustic: 0.15,
      mirror: 0.15,
      saturation: 1.3,
      cursorLight: false,
      shadow: 0,
      borderColor: '#ffffff',
      borderAlpha: 0.35,
      borderWidth: 0.8,
      outlineColor: '#0f172a',
      outlineAlpha: 0.09,
      outlineWidth: 0.65,
      dark: {
        tint: 0.78,
        tintColor: '#181e2b',
        borderColor: '#ffffff',
        borderAlpha: 0.16,
        outlineColor: '#000000',
        outlineAlpha: 0.3,
      },
    },
    className: '',
  }
}

export function searchInputPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
): {
  material: NonNullable<GlassLayerProps['material']>
  tint?: number
  blur?: number
  optics?: GlassOptics
  className: string
} {
  if (appearance === 'frosted-clear') {
    return {
      material: 'tinted',
      className:
        'bg-[#f2f6fc] border border-black/[0.08] text-neutral-900 dark:bg-[#262f42] dark:border-white/[0.14] dark:text-white',
    }
  }
  if (appearance === 'frosted') {
    return {
      material: 'tinted',
      className:
        'bg-[#eaeff6] border border-black/[0.10] text-neutral-900 dark:bg-[#202635] dark:border-white/[0.12] dark:text-white',
    }
  }
  const dark = resolvedTheme === 'dark'
  if (appearance === 'liquid-glass-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.24 : 0.34,
      blur: dark ? 1.8 : 1.2,
      optics: dark ? DARK_CLEAR_SEARCH_INPUT_OPTICS : LIGHT_CLEAR_SEARCH_INPUT_OPTICS,
      className: '',
    }
  }
  return {
    material: 'clear',
    tint: dark ? 0.38 : 0.48,
    blur: dark ? 2.8 : 2.2,
    optics: dark ? DARK_SEARCH_INPUT_OPTICS : LIGHT_SEARCH_INPUT_OPTICS,
    className: '',
  }
}

export function glassButtonPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
): {
  material: NonNullable<GlassLayerProps['material']>
  tint?: number
  className: string
} {
  if (appearance === 'frosted-clear') {
    return {
      material: 'tinted',
      className:
        'bg-[#f1f5fb] text-neutral-800 border border-black/[0.08] dark:bg-[#2a3346] dark:text-neutral-100 dark:border-white/[0.14]',
    }
  }
  if (appearance === 'frosted') {
    return {
      material: 'tinted',
      className:
        'bg-[#e8edf5] text-neutral-800 border border-black/[0.10] dark:bg-[#222938] dark:text-neutral-100 dark:border-white/[0.12]',
    }
  }
  const dark = resolvedTheme === 'dark'
  if (appearance === 'liquid-glass-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.26 : 0.34,
      className: '',
    }
  }
  return {
    material: 'clear',
    tint: dark ? 0.42 : 0.5,
    className: '',
  }
}

export function glassButtonGroupPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
): {
  material: NonNullable<GlassLayerProps['material']>
  tint?: number
  className: string
} {
  const base = glassButtonPropsFor(appearance, resolvedTheme)
  return {
    ...base,
    className: base.className ? base.className : 'text-neutral-800 dark:text-neutral-100',
  }
}

export function glassTabsClassFor(appearance: AppearanceStyle): {
  trackClassName: string
  highlightClassName: string
} {
  const unselected =
    '[&_[role=radio]:not([aria-checked=true])]:text-slate-600 dark:[&_[role=radio]:not([aria-checked=true])]:text-slate-300'
  if (appearance === 'frosted-clear' || appearance === 'frosted') {
    return {
      trackClassName: `border border-black/[0.07] bg-black/[0.05] backdrop-blur-xl dark:border-white/[0.12] dark:bg-white/[0.08] ${unselected}`,
      highlightClassName: 'bg-white shadow-xs dark:bg-[#363d4d]',
    }
  }
  if (appearance === 'liquid-glass-clear') {
    return {
      trackClassName: `border border-black/[0.06] bg-white/42 shadow-[inset_0_1px_0_rgba(255,255,255,0.72),0_2px_10px_rgba(15,23,42,0.05)] dark:border-white/[0.22] dark:bg-white/[0.08] dark:backdrop-blur-md dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.26),0_8px_22px_rgba(0,0,0,0.34)] ${unselected}`,
      highlightClassName:
        'bg-white shadow-[0_1px_3px_rgba(15,23,42,0.08),0_0_0_0.5px_rgba(15,23,42,0.05)] dark:bg-[#313e56] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_2px_10px_rgba(0,0,0,0.38)]',
    }
  }
  return {
    trackClassName: `border border-black/[0.07] bg-white/60 shadow-[inset_0_1px_0_rgba(255,255,255,0.75),0_1px_3px_rgba(15,23,42,0.04)] dark:border-white/[0.18] dark:bg-white/[0.09] dark:backdrop-blur-md dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.20),0_8px_22px_rgba(0,0,0,0.34)] ${unselected}`,
    highlightClassName:
      'bg-white shadow-[0_1px_3px_rgba(15,23,42,0.08),0_0_0_0.5px_rgba(15,23,42,0.05)] dark:bg-[#313e56] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_2px_10px_rgba(0,0,0,0.38)]',
  }
}

export function glassTabPillPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
): {
  material: 'clear'
  tint: number
  blur: number
  optics: GlassOptics
} {
  const dark = resolvedTheme === 'dark'
  if (appearance === 'liquid-glass-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.3 : 0.34,
      blur: 0,
      optics: {
        bendMode: 'edge',
        refraction: 1.15,
        dispersion: 0.2,
        light: dark ? 1.18 : 1.02,
        rim: dark ? 1.3 : 1.05,
        fresnel: dark ? 1.5 : 1.15,
        inner: 0.96,
        reflection: 0.96,
        caustic: 0.88,
        mirror: 0.95,
        saturation: 1.75,
        shadow: 0.36,
        shadowSoftness: 0.55,
        shadowOffset: 0.32,
        cursorLight: true,
        outlineColor: '#0f172a',
        outlineAlpha: 0.08,
        outlineWidth: 0.6,
        dark: {
          tint: 0.32,
          tintColor: '#304368',
          borderColor: '#ffffff',
          borderAlpha: 0.34,
          outlineColor: '#000000',
          outlineAlpha: 0.28,
        },
      },
    }
  }
  if (appearance === 'liquid-glass') {
    return {
      material: 'clear',
      tint: dark ? 0.44 : 0.48,
      blur: 1.0,
      optics: {
        bendMode: 'edge',
        refraction: 1.0,
        dispersion: 0.14,
        light: dark ? 1.1 : 0.98,
        rim: dark ? 1.18 : 0.96,
        fresnel: dark ? 1.35 : 1.05,
        inner: 0.88,
        reflection: 0.88,
        caustic: 0.78,
        mirror: 0.85,
        saturation: 1.65,
        shadow: 0.34,
        shadowSoftness: 0.55,
        shadowOffset: 0.32,
        cursorLight: true,
        outlineColor: '#0f172a',
        outlineAlpha: 0.08,
        outlineWidth: 0.6,
        dark: {
          tint: 0.46,
          tintColor: '#2c3d5e',
          borderColor: '#ffffff',
          borderAlpha: 0.26,
          outlineColor: '#000000',
          outlineAlpha: 0.3,
        },
      },
    }
  }
  if (appearance === 'frosted-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.56 : 0.62,
      blur: 4.5,
      optics: {
        bendMode: 'edge',
        refraction: 0.7,
        dispersion: 0.06,
        light: dark ? 0.92 : 0.86,
        rim: dark ? 0.95 : 0.85,
        fresnel: dark ? 1.1 : 0.9,
        inner: 0.68,
        reflection: 0.68,
        caustic: 0.52,
        mirror: 0.55,
        saturation: 1.5,
        shadow: 0.3,
        shadowSoftness: 0.5,
        shadowOffset: 0.28,
        cursorLight: false,
        outlineColor: '#0f172a',
        outlineAlpha: 0.08,
        outlineWidth: 0.6,
        dark: {
          tint: 0.58,
          tintColor: '#313d55',
          borderColor: '#ffffff',
          borderAlpha: 0.22,
          outlineColor: '#000000',
          outlineAlpha: 0.28,
        },
      },
    }
  }
  return {
    material: 'clear',
    tint: dark ? 0.74 : 0.8,
    blur: 8.5,
    optics: {
      bendMode: 'edge',
      refraction: 0.45,
      dispersion: 0,
      light: dark ? 0.78 : 0.72,
      rim: dark ? 0.75 : 0.7,
      fresnel: dark ? 0.85 : 0.75,
      inner: 0.52,
      reflection: 0.5,
      caustic: 0.35,
      mirror: 0.3,
      saturation: 1.35,
      shadow: 0.26,
      shadowSoftness: 0.45,
      shadowOffset: 0.25,
      cursorLight: false,
      outlineColor: '#0f172a',
      outlineAlpha: 0.09,
      outlineWidth: 0.6,
      dark: {
        tint: 0.74,
        tintColor: '#363d4d',
        borderColor: '#ffffff',
        borderAlpha: 0.18,
        outlineColor: '#000000',
        outlineAlpha: 0.28,
      },
    },
  }
}

export function glassPopoverSurfaceClassFor(appearance: AppearanceStyle): string {
  switch (appearance) {
    case 'liquid-glass-clear':
      return 'bg-[#f8fbff]/[0.14] dark:bg-[#1e2a42]/[0.14] bg-gradient-to-b from-white/[0.26] via-white/[0.06] to-white/[0.12] dark:from-white/[0.09] dark:via-white/[0.02] dark:to-white/[0.04] ring-1 ring-inset ring-white/65 dark:ring-white/[0.24] shadow-[inset_0_1px_0_rgba(255,255,255,0.82),inset_0_-1px_0_rgba(255,255,255,0.28)] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.34),inset_0_-1px_0_rgba(255,255,255,0.10)]'
    case 'liquid-glass':
      return 'bg-[#f6f9ff]/[0.18] dark:bg-[#1b253b]/[0.20] bg-gradient-to-b from-white/[0.22] via-white/[0.05] to-white/[0.10] dark:from-white/[0.07] dark:via-white/[0.02] dark:to-white/[0.03] ring-1 ring-inset ring-white/55 dark:ring-white/[0.18] shadow-[inset_0_1px_0_rgba(255,255,255,0.72)] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.24)]'
    case 'frosted-clear':
      return 'bg-[#f8fafc]/[0.72] dark:bg-[#1d2332]/[0.78] ring-1 ring-inset ring-black/[0.08] dark:ring-white/[0.12]'
    case 'frosted':
      return 'bg-[#f4f6fa]/[0.90] dark:bg-[#191e2a]/[0.90] ring-1 ring-inset ring-black/[0.09] dark:ring-white/[0.11]'
  }
}

export function glassDialogPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
): {
  tint: number
  blur: number
  optics: GlassOptics
} {
  const dark = resolvedTheme === 'dark'
  if (appearance === 'liquid-glass-clear') {
    return {
      tint: dark ? 0.34 : 0.44,
      blur: dark ? 6 : 5,
      optics: {
        bendMode: 'edge',
        bendDepth: 1,
        bendCurve: 1.6,
        frostMix: 1,
        frostEdge: 1,
        refraction: 1.15,
        dispersion: 0.18,
        light: dark ? 1.1 : 1.0,
        rim: dark ? 1.3 : 1.05,
        fresnel: dark ? 1.55 : 1.15,
        inner: 0.82,
        reflection: 0.8,
        caustic: 0.6,
        mirror: 0.8,
        saturation: 1.75,
        cursorLight: true,
        borderColor: '#ffffff',
        borderAlpha: 0.65,
        borderWidth: 1.0,
        outlineColor: '#0f172a',
        outlineAlpha: 0.09,
        outlineWidth: 0.65,
        dark: {
          tint: 0.34,
          tintColor: '#1d2840',
          borderColor: '#ffffff',
          borderAlpha: 0.44,
          outlineColor: '#000000',
          outlineAlpha: 0.32,
        },
      },
    }
  }
  if (appearance === 'frosted-clear') {
    return {
      tint: dark ? 0.68 : 0.72,
      blur: 14,
      optics: {
        bendMode: 'edge',
        bendDepth: 1,
        bendCurve: 1.6,
        frostMix: 1,
        frostEdge: 1,
        refraction: 0.5,
        dispersion: 0.04,
        light: 0.45,
        rim: 0.6,
        fresnel: 0.6,
        inner: 0.4,
        reflection: 0.4,
        caustic: 0.2,
        mirror: 0.25,
        saturation: 1.4,
        cursorLight: false,
        borderColor: '#ffffff',
        borderAlpha: 0.45,
        borderWidth: 0.9,
        outlineColor: '#0f172a',
        outlineAlpha: 0.08,
        outlineWidth: 0.6,
        dark: {
          tint: 0.68,
          tintColor: '#1a202e',
          borderColor: '#ffffff',
          borderAlpha: 0.18,
          outlineColor: '#000000',
          outlineAlpha: 0.28,
        },
      },
    }
  }
  if (appearance === 'frosted') {
    return {
      tint: dark ? 0.84 : 0.88,
      blur: 20,
      optics: {
        bendMode: 'edge',
        bendDepth: 1,
        bendCurve: 1.6,
        frostMix: 1,
        frostEdge: 1,
        refraction: 0.3,
        dispersion: 0,
        light: 0.3,
        rim: 0.45,
        fresnel: 0.45,
        inner: 0.3,
        reflection: 0.26,
        caustic: 0.12,
        mirror: 0.15,
        saturation: 1.3,
        cursorLight: false,
        borderColor: '#ffffff',
        borderAlpha: 0.35,
        borderWidth: 0.8,
        outlineColor: '#0f172a',
        outlineAlpha: 0.09,
        outlineWidth: 0.65,
        dark: {
          tint: 0.84,
          tintColor: '#181c26',
          borderColor: '#ffffff',
          borderAlpha: 0.14,
          outlineColor: '#000000',
          outlineAlpha: 0.3,
        },
      },
    }
  }
  return {
    tint: dark ? 0.5 : 0.6,
    blur: 8,
    optics: {
      bendMode: 'edge',
      bendDepth: 1,
      bendCurve: 1.6,
      frostMix: 1,
      frostEdge: 1,
      refraction: 1.0,
      dispersion: 0.14,
      light: dark ? 1.0 : 0.92,
      rim: dark ? 1.15 : 0.95,
      fresnel: dark ? 1.35 : 1.05,
      inner: 0.68,
      reflection: 0.68,
      caustic: 0.5,
      mirror: 0.68,
      saturation: 1.65,
      cursorLight: true,
      borderColor: '#ffffff',
      borderAlpha: 0.55,
      borderWidth: 0.95,
      outlineColor: '#0f172a',
      outlineAlpha: 0.09,
      outlineWidth: 0.65,
      dark: {
        tint: 0.5,
        tintColor: '#192236',
        borderColor: '#ffffff',
        borderAlpha: 0.36,
        outlineColor: '#000000',
        outlineAlpha: 0.34,
      },
    },
  }
}

export function glassPopoverTriggerPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
): {
  material: NonNullable<GlassLayerProps['material']>
  tint?: number
  blur?: number
  optics?: GlassOptics
  className: string
} {
  if (appearance === 'frosted-clear') {
    return {
      material: 'tinted',
      className:
        'bg-[#f1f5fb] border border-black/[0.08] text-neutral-800 dark:bg-[#2a3346] dark:border-white/[0.14] dark:text-neutral-100',
    }
  }
  if (appearance === 'frosted') {
    return {
      material: 'tinted',
      className:
        'bg-[#e8edf5] border border-black/[0.10] text-neutral-800 dark:bg-[#222938] dark:border-white/[0.12] dark:text-neutral-100',
    }
  }
  const dark = resolvedTheme === 'dark'
  const fallbackCls =
    'border border-black/10 bg-white/60 text-neutral-900 dark:border-white/15 dark:bg-white/10 dark:text-white data-[glass-tone=dark]:text-white data-[glass-tone=light]:text-neutral-900'
  if (appearance === 'liquid-glass-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.26 : 0.34,
      blur: 0,
      optics: {
        bendMode: 'edge',
        refraction: 1.15,
        dispersion: 0.18,
        light: dark ? 1.15 : 1.0,
        rim: dark ? 1.25 : 1.0,
        fresnel: dark ? 1.45 : 1.05,
        inner: 1.0,
        reflection: 1.0,
        caustic: 0.95,
        mirror: 1.0,
        saturation: 1.75,
        shadow: 0.95,
        cursorLight: true,
        outlineColor: '#0f172a',
        outlineAlpha: 0.08,
        outlineWidth: 0.65,
        dark: {
          tint: 0.26,
          tintColor: '#263552',
          borderColor: '#ffffff',
          borderAlpha: 0.24,
          outlineColor: '#000000',
          outlineAlpha: 0.3,
        },
      },
      className: fallbackCls,
    }
  }
  return {
    material: 'clear',
    tint: dark ? 0.42 : 0.5,
    blur: 1.0,
    optics: {
      bendMode: 'edge',
      refraction: 1.0,
      dispersion: 0.14,
      light: dark ? 1.08 : 0.96,
      rim: dark ? 1.15 : 0.95,
      fresnel: dark ? 1.3 : 1.0,
      inner: 0.92,
      reflection: 0.92,
      caustic: 0.85,
      mirror: 0.9,
      saturation: 1.65,
      shadow: 0.9,
      cursorLight: true,
      outlineColor: '#0f172a',
      outlineAlpha: 0.08,
      outlineWidth: 0.65,
      dark: {
        tint: 0.42,
        tintColor: '#212e48',
        borderColor: '#ffffff',
        borderAlpha: 0.2,
        outlineColor: '#000000',
        outlineAlpha: 0.32,
      },
    },
    className: fallbackCls,
  }
}

export function glassPopoverCardPropsFor(
  appearance: AppearanceStyle,
  resolvedTheme: ResolvedTheme,
): {
  material: NonNullable<GlassLayerProps['material']>
  tint?: number
  blur?: number
  optics?: GlassOptics
  className: string
} {
  const dark = resolvedTheme === 'dark'
  const outerShadow =
    'shadow-[0_24px_60px_rgba(15,23,42,0.18)] dark:shadow-[0_28px_68px_rgba(0,0,0,0.48)]'
  if (appearance === 'frosted-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.72 : 0.8,
      blur: 16,
      optics: {
        bendMode: 'edge',
        bendDepth: 1,
        bendCurve: 1.6,
        frostMix: 1,
        frostEdge: 1,
        refraction: 0.65,
        dispersion: 0.05,
        light: 0.55,
        rim: 0.72,
        fresnel: 0.72,
        inner: 0.48,
        reflection: 0.48,
        caustic: 0.28,
        mirror: 0.32,
        saturation: 1.45,
        cursorLight: false,
        shadow: 0,
        borderColor: '#ffffff',
        borderAlpha: 0.48,
        borderWidth: 0.9,
        outlineColor: '#0f172a',
        outlineAlpha: 0.09,
        outlineWidth: 0.65,
        dark: {
          tint: 0.72,
          tintColor: '#1d2434',
          borderColor: '#ffffff',
          borderAlpha: 0.22,
          outlineColor: '#000000',
          outlineAlpha: 0.3,
        },
      },
      className: outerShadow,
    }
  }
  if (appearance === 'frosted') {
    return {
      material: 'clear',
      tint: dark ? 0.86 : 0.9,
      blur: 20,
      optics: {
        bendMode: 'edge',
        bendDepth: 1,
        bendCurve: 1.6,
        frostMix: 1,
        frostEdge: 1,
        refraction: 0.35,
        dispersion: 0,
        light: 0.35,
        rim: 0.52,
        fresnel: 0.52,
        inner: 0.34,
        reflection: 0.32,
        caustic: 0.16,
        mirror: 0.15,
        saturation: 1.3,
        cursorLight: false,
        shadow: 0,
        borderColor: '#ffffff',
        borderAlpha: 0.36,
        borderWidth: 0.8,
        outlineColor: '#0f172a',
        outlineAlpha: 0.1,
        outlineWidth: 0.65,
        dark: {
          tint: 0.86,
          tintColor: '#171c28',
          borderColor: '#ffffff',
          borderAlpha: 0.16,
          outlineColor: '#000000',
          outlineAlpha: 0.32,
        },
      },
      className: outerShadow,
    }
  }
  if (appearance === 'liquid-glass-clear') {
    return {
      material: 'clear',
      tint: dark ? 0.5 : 0.64,
      blur: dark ? 11 : 10,
      optics: {
        bendMode: 'edge',
        bendDepth: 1,
        bendCurve: 1.6,
        frostMix: 1,
        frostEdge: 1,
        refraction: 1.15,
        dispersion: 0.18,
        light: dark ? 1.12 : 1.0,
        rim: dark ? 1.35 : 1.08,
        fresnel: dark ? 1.6 : 1.25,
        inner: 0.88,
        reflection: 0.85,
        caustic: 0.68,
        mirror: 0.85,
        saturation: 1.75,
        cursorLight: true,
        shadow: 0,
        borderColor: '#ffffff',
        borderAlpha: 0.7,
        borderWidth: 1.0,
        outlineColor: '#0f172a',
        outlineAlpha: 0.09,
        outlineWidth: 0.65,
        dark: {
          tint: 0.5,
          tintColor: '#1d2840',
          borderColor: '#ffffff',
          borderAlpha: 0.44,
          outlineColor: '#000000',
          outlineAlpha: 0.34,
        },
      },
      className: outerShadow,
    }
  }
  return {
    material: 'clear',
    tint: dark ? 0.62 : 0.74,
    blur: dark ? 14 : 13,
    optics: {
      bendMode: 'edge',
      bendDepth: 1,
      bendCurve: 1.6,
      frostMix: 1,
      frostEdge: 1,
      refraction: 1.0,
      dispersion: 0.14,
      light: dark ? 1.02 : 0.94,
      rim: dark ? 1.15 : 0.95,
      fresnel: dark ? 1.35 : 1.05,
      inner: 0.74,
      reflection: 0.72,
      caustic: 0.56,
      mirror: 0.72,
      saturation: 1.65,
      cursorLight: true,
      shadow: 0,
      borderColor: '#ffffff',
      borderAlpha: 0.58,
      borderWidth: 0.95,
      outlineColor: '#0f172a',
      outlineAlpha: 0.09,
      outlineWidth: 0.65,
      dark: {
        tint: 0.62,
        tintColor: '#192236',
        borderColor: '#ffffff',
        borderAlpha: 0.34,
        outlineColor: '#000000',
        outlineAlpha: 0.36,
      },
    },
    className: outerShadow,
  }
}

/** Re-samples settled popover child glass layers after the container paints at full scale. */
export function schedulePopoverGlassSync(getContentRoot: () => HTMLElement | null): () => void {
  if (typeof window === 'undefined') return () => {}
  let raf = 0
  const timer = window.setTimeout(() => {
    const card = getContentRoot()?.closest<HTMLElement>('[data-findex-popover]')
    if (!card) return
    card.dispatchEvent(new Event('glass-measure'))
    raf = window.requestAnimationFrame(() => {
      card.dispatchEvent(new Event('scroll'))
      for (const host of card.querySelectorAll<HTMLElement>('[data-glass-host]')) {
        host.dispatchEvent(new Event('glass-measure'))
      }
    })
  }, 220)
  return () => {
    window.clearTimeout(timer)
    if (raf) window.cancelAnimationFrame(raf)
  }
}

export function resolveThemeMode(mode: ThemeMode): ResolvedTheme {
  if (mode === 'light' || mode === 'dark') return mode
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
  }
  return 'light'
}

export function applyThemeToDocument(mode: ThemeMode): ResolvedTheme {
  const resolved = resolveThemeMode(mode)
  if (typeof document !== 'undefined') {
    const root = document.documentElement
    root.dataset.theme = resolved
    root.dataset.themeMode = mode
    root.classList.toggle('dark', resolved === 'dark')
    root.style.colorScheme = resolved
  }
  return resolved
}

export function probeWebGL2Support(): boolean {
  if (typeof document === 'undefined') return false
  try {
    const canvas = document.createElement('canvas')
    const gl = canvas.getContext('webgl2')
    const ok = Boolean(gl)
    if (!ok) {
      document.documentElement.dataset.glassFallback = 'true'
    }
    return ok
  } catch {
    document.documentElement.dataset.glassFallback = 'true'
    return false
  }
}

export function installWebGLFallbackWatcher(): () => void {
  if (typeof window === 'undefined' || typeof document === 'undefined') {
    return () => {}
  }
  probeWebGL2Support()
  const onLost = (event: Event) => {
    event.preventDefault?.()
    document.documentElement.dataset.glassFallback = 'true'
  }
  const onRestored = () => {
    delete document.documentElement.dataset.glassFallback
  }
  window.addEventListener('webglcontextlost', onLost, true)
  window.addEventListener('webglcontextrestored', onRestored, true)
  return () => {
    window.removeEventListener('webglcontextlost', onLost, true)
    window.removeEventListener('webglcontextrestored', onRestored, true)
  }
}
