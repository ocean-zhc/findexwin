import { SegmentedControl, SegmentedControlItem } from '@ui-sdk/react/segmented-control'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import {
  SPRINGS,
  clamp,
  getGlassEngine,
  stepSpring,
  type Spring,
} from '@/components/liquid-glass/engine'
import { GlassLayer, lightGlass } from '@/components/liquid-glass/glass-layer'
import type { GlassTabOption, GlassTabsProps } from '@/components/liquid-glass/glass-tabs'
import { glassTabPillPropsFor, type ResolvedTheme } from '@/lib/theme'
import type { AppearanceStyle } from '@/lib/types'

export type { GlassTabOption }

export type LiquidGlassTabsProps<T extends string> = GlassTabsProps<T> & {
  appearance: AppearanceStyle
  resolvedTheme: ResolvedTheme
}

type Box = { x: number; y: number; w: number; h: number }
type OptionEntry<T extends string> = Box & { value: T }

const sizes = {
  sm: 'h-7 px-3 text-xs gap-1.5 [&_svg]:size-3.5',
  md: 'h-8 px-3.5 text-[13px] gap-1.5 [&_svg]:size-4',
  lg: 'h-10 px-4 text-sm gap-2 [&_svg]:size-4',
}

const stacked = {
  sm: 'rounded-[18px]',
  md: 'rounded-[20px]',
  lg: 'rounded-[24px]',
}

function measureItem(root: HTMLElement, el: HTMLElement): Box {
  if (el.offsetParent === root) {
    return {
      x: el.offsetLeft,
      y: el.offsetTop,
      w: el.offsetWidth,
      h: el.offsetHeight,
    }
  }
  const a = root.getBoundingClientRect()
  const b = el.getBoundingClientRect()
  return {
    x: b.left - a.left - root.clientLeft,
    y: b.top - a.top - root.clientTop,
    w: b.width,
    h: b.height,
  }
}

function sameBox(a: Box | null, b: Box | null): boolean {
  if (!a || !b) return a === b
  return (
    Math.abs(a.x - b.x) < 0.5 &&
    Math.abs(a.y - b.y) < 0.5 &&
    Math.abs(a.w - b.w) < 0.5 &&
    Math.abs(a.h - b.h) < 0.5
  )
}

function applyBox(pill: HTMLElement, x: number, y: number, w: number, h: number) {
  pill.style.left = `${x.toFixed(2)}px`
  pill.style.top = `${y.toFixed(2)}px`
  pill.style.width = `${w.toFixed(2)}px`
  pill.style.height = `${h.toFixed(2)}px`
  pill.style.opacity = '1'
  pill.dispatchEvent(new Event('glass-measure'))
}

/**
 * Segmented control powered by a single persistent WebGL2 Liquid Glass pill driven by
 * spring physics. Keeping one mounted GlassLayer across selection changes avoids
 * highlight flashes, DOM-snapshot hitches, and settle handoff pops.
 */
export function LiquidGlassTabs<T extends string>({
  options,
  value,
  onValueChange,
  orientation = 'horizontal',
  name,
  size = 'md',
  highlightClassName = 'bg-white dark:bg-[#313e56]',
  appearance,
  resolvedTheme,
  className = '',
  ...aria
}: LiquidGlassTabsProps<T>) {
  const vertical = orientation === 'vertical'
  const corners = /(^|\s)!?rounded-/.test(className) ? '' : vertical ? stacked[size] : 'rounded-full'
  const pillLook = glassTabPillPropsFor(appearance, resolvedTheme)

  const rootRef = useRef<HTMLDivElement>(null)
  const pillRef = useRef<HTMLSpanElement>(null)
  const optionsRef = useRef(options)
  optionsRef.current = options
  const valueRef = useRef(value)
  valueRef.current = value
  const onValueChangeRef = useRef(onValueChange)
  onValueChangeRef.current = onValueChange
  const verticalRef = useRef(vertical)
  verticalRef.current = vertical

  const mxRef = useRef<Spring>({ x: 0, v: 0 })
  const myRef = useRef<Spring>({ x: 0, v: 0 })
  const mwRef = useRef<Spring>({ x: 0, v: 0 })
  const mhRef = useRef<Spring>({ x: 0, v: 0 })
  const placedRef = useRef(false)
  const targetRef = useRef<Box | null>(null)
  const dragGoalRef = useRef<Box | null>(null)
  const draggingRef = useRef(false)
  const stopDriveRef = useRef<(() => void) | null>(null)
  const lastDragValueRef = useRef<T | null>(null)
  const suppressClickRef = useRef(false)
  const suppressTimerRef = useRef(0)

  const [pulseTick, setPulseTick] = useState(0)

  const place = useCallback((b: Box) => {
    mxRef.current.x = b.x
    myRef.current.x = b.y
    mwRef.current.x = b.w
    mhRef.current.x = b.h
    mxRef.current.v = 0
    myRef.current.v = 0
    mwRef.current.v = 0
    mhRef.current.v = 0
  }, [])

  const stopDriver = useCallback(() => {
    stopDriveRef.current?.()
    stopDriveRef.current = null
  }, [])

  const readOptionBoxes = useCallback((root: HTMLElement): OptionEntry<T>[] => {
    const els = Array.from(root.querySelectorAll<HTMLElement>('[role="radio"], [role="tab"]'))
    const opts = optionsRef.current
    const entries: OptionEntry<T>[] = []
    for (let i = 0; i < els.length && i < opts.length; i += 1) {
      const box = measureItem(root, els[i]!)
      if (box.w < 1 || box.h < 1) continue
      entries.push({ ...box, value: opts[i]!.value })
    }
    return entries
  }, [])

  const measureSelected = useCallback((root: HTMLElement): Box | null => {
    const els = Array.from(root.querySelectorAll<HTMLElement>('[role="radio"], [role="tab"]'))
    const idx = optionsRef.current.findIndex((o) => o.value === valueRef.current)
    const selectedEl =
      (idx >= 0 ? els[idx] : undefined) ??
      root.querySelector<HTMLElement>('[aria-checked="true"], [aria-selected="true"]')
    if (!selectedEl) return null
    const box = measureItem(root, selectedEl)
    return box.w < 1 || box.h < 1 ? null : box
  }, [])

  const startMotion = useCallback(() => {
    const pill = pillRef.current
    if (!pill) return

    const reduced =
      typeof window !== 'undefined' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches

    if (reduced) {
      stopDriver()
      const goal = dragGoalRef.current ?? targetRef.current
      if (goal) {
        place(goal)
        applyBox(pill, goal.x, goal.y, goal.w, goal.h)
      }
      return
    }

    if (stopDriveRef.current) return

    const stepFrame = (dt: number): boolean => {
      const el = pillRef.current
      const goal = dragGoalRef.current ?? targetRef.current
      if (!el || !goal) {
        stopDriveRef.current = null
        return false
      }
      const spring = draggingRef.current ? SPRINGS.drag : SPRINGS.slide
      const mx = mxRef.current
      const my = myRef.current
      const mw = mwRef.current
      const mh = mhRef.current
      const a = stepSpring(mx, goal.x, spring, dt)
      const b = stepSpring(my, goal.y, spring, dt)
      const c = stepSpring(mw, goal.w, spring, dt)
      const d = stepSpring(mh, goal.h, spring, dt)
      const moving = draggingRef.current || a || b || c || d

      if (!moving) {
        place(goal)
        applyBox(el, goal.x, goal.y, goal.w, goal.h)
        stopDriveRef.current = null
        return false
      }

      applyBox(el, mx.x, my.x, mw.x, mh.x)
      return true
    }

    const engine = getGlassEngine()
    if (engine) {
      const cancel = engine.drive(stepFrame)
      stopDriveRef.current = cancel
      return
    }

    let rafId = 0
    let lastTime = performance.now()
    let active = true
    const tick = (now: number) => {
      if (!active) return
      const dt = Math.min(0.05, Math.max(0.001, (now - lastTime) / 1000))
      lastTime = now
      if (stepFrame(dt) && active) {
        rafId = requestAnimationFrame(tick)
      }
    }
    stopDriveRef.current = () => {
      active = false
      cancelAnimationFrame(rafId)
    }
    rafId = requestAnimationFrame(tick)
  }, [place, stopDriver])

  // Sync pill target on value / layout changes
  useLayoutEffect(() => {
    const root = rootRef.current
    const pill = pillRef.current
    if (!root || !pill) return

    const next = measureSelected(root)
    if (!next) {
      stopDriver()
      targetRef.current = null
      placedRef.current = false
      pill.style.opacity = '0'
      return
    }

    if (!placedRef.current) {
      targetRef.current = next
      placedRef.current = true
      place(next)
      applyBox(pill, next.x, next.y, next.w, next.h)
      return
    }

    const changed = !sameBox(targetRef.current, next)
    targetRef.current = next
    if (!changed && !draggingRef.current) {
      return
    }

    const fromDragSameValue = lastDragValueRef.current !== null && lastDragValueRef.current === value
    lastDragValueRef.current = null
    const reduced =
      typeof window !== 'undefined' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches

    if (!reduced && !fromDragSameValue && changed) {
      setPulseTick((n) => n + 1)
    }
    startMotion()
  }, [measureSelected, options.length, orientation, place, size, startMotion, stopDriver, value])

  // Re-sync silently when the container or tab labels resize while at rest
  useEffect(() => {
    const root = rootRef.current
    if (!root) return

    const ro = new ResizeObserver(() => {
      if (draggingRef.current || stopDriveRef.current) return
      const pill = pillRef.current
      if (!pill) return
      const next = measureSelected(root)
      if (!next) return
      targetRef.current = next
      placedRef.current = true
      place(next)
      applyBox(pill, next.x, next.y, next.w, next.h)
    })

    ro.observe(root)
    const items = root.querySelectorAll<HTMLElement>('[role="radio"], [role="tab"]')
    for (const item of items) ro.observe(item)
    return () => ro.disconnect()
  }, [measureSelected, options.length, orientation, place, size])

  // Smooth pointer drag across tabs with click suppression on drag release
  useEffect(() => {
    const root = rootRef.current
    if (!root) return

    const prevTouchAction = root.style.touchAction
    root.style.touchAction = vertical ? 'pan-x' : 'pan-y'

    let pointerId = -1
    let downX = 0
    let downY = 0
    let moved = false

    const localCoords = (e: PointerEvent) => {
      const r = root.getBoundingClientRect()
      return {
        x: e.clientX - r.left - root.clientLeft,
        y: e.clientY - r.top - root.clientTop,
      }
    }

    const nearestOption = (px: number, py: number, all: OptionEntry<T>[]) => {
      let best = all[0]
      let bestDist = Infinity
      for (const o of all) {
        const cx = o.x + o.w / 2
        const cy = o.y + o.h / 2
        const dist = verticalRef.current
          ? Math.abs(cy - py) + Math.max(0, Math.abs(cx - px) - o.w / 2) * 3
          : Math.abs(cx - px) + Math.abs(cy - py) * 3
        if (dist < bestDist) {
          bestDist = dist
          best = o
        }
      }
      return best
    }

    const onClickCapture = (e: MouseEvent) => {
      if (!suppressClickRef.current) return
      suppressClickRef.current = false
      window.clearTimeout(suppressTimerRef.current)
      e.preventDefault()
      e.stopPropagation()
    }

    const onMove = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return
      const { x, y } = localCoords(e)
      const delta = verticalRef.current ? y - downY : x - downX
      if (!moved && Math.abs(delta) < 4) return

      const all = readOptionBoxes(root)
      if (!all.length) return
      const near = nearestOption(x, y, all)
      if (!near) return

      if (!moved) {
        moved = true
        draggingRef.current = true
        if (pillRef.current) lightGlass(pillRef.current)
      }

      if (verticalRef.current) {
        const centers = all.map((o) => o.y + o.h / 2)
        const clampedCenter = clamp(y, Math.min(...centers), Math.max(...centers))
        dragGoalRef.current = {
          x: near.x,
          y: clampedCenter - near.h / 2,
          w: near.w,
          h: near.h,
        }
      } else {
        const centers = all.map((o) => o.x + o.w / 2)
        const clampedCenter = clamp(x, Math.min(...centers), Math.max(...centers))
        dragGoalRef.current = {
          x: clampedCenter - near.w / 2,
          y: near.y,
          w: near.w,
          h: near.h,
        }
      }
      startMotion()
    }

    const cleanupDrag = () => {
      pointerId = -1
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      window.removeEventListener('pointercancel', onUp)
    }

    const onUp = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return
      const wasMoved = moved
      const { x, y } = localCoords(e)
      cleanupDrag()
      draggingRef.current = false
      dragGoalRef.current = null

      if (wasMoved) {
        suppressClickRef.current = true
        window.clearTimeout(suppressTimerRef.current)
        suppressTimerRef.current = window.setTimeout(() => {
          suppressClickRef.current = false
        }, 120)

        if (e.type === 'pointerup') {
          const all = readOptionBoxes(root)
          const near = all.length ? nearestOption(x, y, all) : undefined
          if (near && near.value !== valueRef.current) {
            lastDragValueRef.current = near.value
            onValueChangeRef.current(near.value)
            return
          }
        }
      }
      startMotion()
    }

    const onDown = (e: PointerEvent) => {
      if (e.button !== 0 || pointerId !== -1) return
      const option =
        e.target instanceof Element ? e.target.closest('[role="radio"], [role="tab"]') : null
      if (!option || option.matches(':disabled, [aria-disabled="true"], [data-disabled]')) return
      const reduced =
        typeof window !== 'undefined' &&
        window.matchMedia('(prefers-reduced-motion: reduce)').matches
      if (reduced || !targetRef.current) return

      pointerId = e.pointerId
      moved = false
      const coords = localCoords(e)
      downX = coords.x
      downY = coords.y
      window.addEventListener('pointermove', onMove)
      window.addEventListener('pointerup', onUp)
      window.addEventListener('pointercancel', onUp)
    }

    root.addEventListener('pointerdown', onDown)
    root.addEventListener('click', onClickCapture, { capture: true })

    return () => {
      cleanupDrag()
      window.clearTimeout(suppressTimerRef.current)
      root.removeEventListener('pointerdown', onDown)
      root.removeEventListener('click', onClickCapture, { capture: true })
      root.style.touchAction = prevTouchAction
    }
  }, [readOptionBoxes, startMotion, vertical])

  useEffect(() => () => stopDriver(), [stopDriver])

  return (
    <SegmentedControl<T>
      ref={rootRef}
      aria-label={aria['aria-label']}
      value={value}
      onValueChange={(next) => {
        if (next !== null) onValueChange(next)
      }}
      orientation={orientation}
      name={name}
      className={`relative isolate inline-flex ${vertical ? 'flex-col items-stretch' : 'items-center'} gap-1 ${corners} bg-black/[0.05] p-1 dark:bg-white/[0.08] ${className}`}
    >
      <span
        ref={pillRef}
        aria-hidden="true"
        data-glass-host=""
        data-tab-pill-glass=""
        className={`pointer-events-none absolute top-0 left-0 z-10 rounded-full ${highlightClassName}`}
        style={{ opacity: 0 }}
      >
        <GlassLayer
          material={pillLook.material}
          tint={pillLook.tint}
          blur={pillLook.blur}
          optics={pillLook.optics}
          slack={vertical ? { x: 12, y: 360 } : { x: 680, y: 12 }}
          except="[data-tab-pill-fg]"
          swell={true}
          pull={false}
          pulse={pulseTick}
          pulseHold={0.14}
        />
      </span>
      {options.map((o) => {
        const selected = o.value === value
        return (
          <SegmentedControlItem
            key={o.value}
            value={o.value}
            aria-label={o['aria-label']}
            className={`relative z-20 inline-flex cursor-pointer items-center justify-center rounded-full font-semibold whitespace-nowrap transition-colors duration-150 outline-none select-none focus-visible:ring-2 focus-visible:ring-[#3291FF] [&_svg]:shrink-0 ${sizes[size]} ${
              selected
                ? 'text-neutral-900 dark:text-white'
                : 'text-neutral-500 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-white'
            }`}
          >
            {o.icon && (
              <span data-tab-pill-fg="" className="relative z-20 flex">
                {o.icon}
              </span>
            )}
            {o.label !== undefined && o.label !== null && o.label !== '' && (
              <span data-tab-pill-fg="" className="relative z-20">
                {o.label}
              </span>
            )}
          </SegmentedControlItem>
        )
      })}
    </SegmentedControl>
  )
}

export default LiquidGlassTabs
