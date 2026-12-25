#!/usr/bin/env swift
// Generates Findex's monochrome macOS template menu-bar icons and unified Liquid Obsidian
// magnifying-glass-with-F App Main Icon assets using CoreGraphics + AppKit + iconutil.

import AppKit
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let scriptDir = URL(fileURLWithPath: CommandLine.arguments[0]).standardizedFileURL.deletingLastPathComponent()
let coreDir = scriptDir.deletingLastPathComponent()
let tauriIconsDir = coreDir.appendingPathComponent("shell/src-tauri/icons")
let frontendPublicDir = coreDir.appendingPathComponent("shell/frontend/public")
let macResourcesDir = coreDir.appendingPathComponent("Sources/FindexApp/Resources")
let previewSheetPath = ProcessInfo.processInfo.environment["ICON_PREVIEW_PATH"]

let fm = FileManager.default
for dir in [tauriIconsDir, frontendPublicDir, macResourcesDir] {
    try fm.createDirectory(at: dir, withIntermediateDirectories: true)
}

func makeContext(width: Int, height: Int) -> CGContext {
    let colorSpace = CGColorSpaceCreateDeviceRGB()
    let ctx = CGContext(
        data: nil,
        width: width,
        height: height,
        bitsPerComponent: 8,
        bytesPerRow: width * 4,
        space: colorSpace,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    )!
    ctx.setAllowsAntialiasing(true)
    ctx.setShouldAntialias(true)
    ctx.interpolationQuality = .high
    // Flip to top-left origin matching SVG/PNG coordinates
    ctx.translateBy(x: 0, y: CGFloat(height))
    ctx.scaleBy(x: 1, y: -1)
    return ctx
}

func pngData(from image: CGImage) -> Data {
    let data = NSMutableData()
    let dest = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, image, nil)
    precondition(CGImageDestinationFinalize(dest), "Failed to encode PNG")
    return data as Data
}

func writePNG(_ image: CGImage, to url: URL) throws {
    try pngData(from: image).write(to: url, options: .atomic)
}

func rgbaColor(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1.0) -> CGColor {
    CGColor(colorSpace: CGColorSpaceCreateDeviceRGB(), components: [r, g, b, a])!
}

func makeGradient(_ stops: [(CGFloat, CGColor)]) -> CGGradient {
    let colors = stops.map(\.1) as CFArray
    let locations = stops.map(\.0)
    return CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: colors, locations: locations)!
}

// MARK: - Unified Magnifying Glass + F Geometry (36x36 canonical unit grid)

struct GlyphMetrics {
    static let grid: CGFloat = 36.0
    static let lensCenter = CGPoint(x: 15.2, y: 15.2)
    static let ringRadius: CGFloat = 10.4
    static let ringStroke: CGFloat = 3.2
    static let handleStroke: CGFloat = 4.0
    static let handleEnd = CGPoint(x: 31.2, y: 31.2)
    static let innerApertureRadius: CGFloat = ringRadius - ringStroke * 0.5 // 8.8
    static let handleStart: CGPoint = {
        let diag = CGFloat(0.7071067811865476)
        return CGPoint(x: lensCenter.x + ringRadius * diag, y: lensCenter.y + ringRadius * diag)
    }()

    static func addRoundedRect(_ path: CGMutablePath, x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat, r: CGFloat) {
        path.addRoundedRect(in: CGRect(x: x, y: y, width: w, height: h), cornerWidth: r, cornerHeight: r)
    }

    static func fPath() -> CGPath {
        let p = CGMutablePath()
        // Vertical stem
        addRoundedRect(p, x: 11.8, y: 10.4, w: 2.6, h: 9.6, r: 0.7)
        // Top bar
        addRoundedRect(p, x: 11.8, y: 10.4, w: 7.4, h: 2.4, r: 0.7)
        // Middle bar
        addRoundedRect(p, x: 11.8, y: 14.4, w: 6.0, h: 2.2, r: 0.7)
        return p
    }

    static func pausedBarsPath() -> CGPath {
        let p = CGMutablePath()
        addRoundedRect(p, x: 12.2, y: 10.8, w: 2.2, h: 8.8, r: 0.9)
        addRoundedRect(p, x: 16.0, y: 10.8, w: 2.2, h: 8.8, r: 0.9)
        return p
    }

    static func lensRingPath(center: CGPoint = lensCenter, radius: CGFloat = ringRadius) -> CGPath {
        let p = CGMutablePath()
        p.addEllipse(in: CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2))
        return p
    }

    static func handlePath() -> CGPath {
        let p = CGMutablePath()
        p.move(to: handleStart)
        p.addLine(to: handleEnd)
        return p
    }

    /// Combined filled silhouette of ring, round-capped handle, and inner F/pause marks (in 36x36 space).
    /// Using stroked-copy paths ensures gradients and shadows apply cleanly across the whole glyph as one surface.
    static func combinedSilhouettePath(paused: Bool) -> CGPath {
        let ringOutline = lensRingPath().copy(
            strokingWithWidth: ringStroke,
            lineCap: .round,
            lineJoin: .round,
            miterLimit: 4
        )
        let handleOutline = handlePath().copy(
            strokingWithWidth: handleStroke,
            lineCap: .round,
            lineJoin: .round,
            miterLimit: 4
        )
        let out = CGMutablePath()
        out.addPath(ringOutline)
        out.addPath(handleOutline)
        out.addPath(paused ? pausedBarsPath() : fPath())
        return out
    }
}

/// Renders a 36x36 monochrome black template PNG (alpha-only mask for macOS NSImage template mode).
func renderTrayIcon(size: Int = 36, alpha: CGFloat = 1.0, paused: Bool = false) -> CGImage {
    let ctx = makeContext(width: size, height: size)
    let scale = CGFloat(size) / GlyphMetrics.grid
    ctx.scaleBy(x: scale, y: scale)

    // Render into a transparency layer when dimmed so overlapping strokes/bars never double-darken
    ctx.setAlpha(alpha)
    ctx.beginTransparencyLayer(auxiliaryInfo: nil)
    ctx.setAlpha(1.0)

    let black = rgbaColor(0, 0, 0, 1)
    ctx.setFillColor(black)
    ctx.setStrokeColor(black)

    ctx.addPath(GlyphMetrics.lensRingPath())
    ctx.setLineWidth(GlyphMetrics.ringStroke)
    ctx.strokePath()

    ctx.addPath(GlyphMetrics.handlePath())
    ctx.setLineWidth(GlyphMetrics.handleStroke)
    ctx.setLineCap(.round)
    ctx.strokePath()

    ctx.addPath(paused ? GlyphMetrics.pausedBarsPath() : GlyphMetrics.fPath())
    ctx.fillPath()

    ctx.endTransparencyLayer()
    return ctx.makeImage()!
}

// MARK: - App Main Icon (Liquid Obsidian & Frosted Crystal Glass)

/// Smooth rounded-rect path approximating Apple's continuous squircle corner curve.
func squirclePath(in rect: CGRect, radius r: CGFloat) -> CGPath {
    let radius = min(r, min(rect.width, rect.height) * 0.5)
    let p = CGMutablePath()
    let x0 = rect.minX, y0 = rect.minY, x1 = rect.maxX, y1 = rect.maxY
    // Slightly extended tangent span (1.28r) with pulled-in control points yields smooth G2-like corners
    let s = min(radius * 1.24, min(rect.width, rect.height) * 0.49)
    let c = radius * 0.36

    p.move(to: CGPoint(x: x0 + s, y: y0))
    p.addLine(to: CGPoint(x: x1 - s, y: y0))
    p.addCurve(
        to: CGPoint(x: x1, y: y0 + s),
        control1: CGPoint(x: x1 - c, y: y0),
        control2: CGPoint(x: x1, y: y0 + c)
    )
    p.addLine(to: CGPoint(x: x1, y: y1 - s))
    p.addCurve(
        to: CGPoint(x: x1 - s, y: y1),
        control1: CGPoint(x: x1, y: y1 - c),
        control2: CGPoint(x: x1 - c, y: y1)
    )
    p.addLine(to: CGPoint(x: x0 + s, y: y1))
    p.addCurve(
        to: CGPoint(x: x0, y: y1 - s),
        control1: CGPoint(x: x0 + c, y: y1),
        control2: CGPoint(x: x0, y: y1 - c)
    )
    p.addLine(to: CGPoint(x: x0, y: y0 + s))
    p.addCurve(
        to: CGPoint(x: x0 + s, y: y0),
        control1: CGPoint(x: x0, y: y0 + c),
        control2: CGPoint(x: x0 + c, y: y0)
    )
    p.closeSubpath()
    return p
}

func renderAppIcon(size: Int, fullBleed: Bool) -> CGImage {
    let ctx = makeContext(width: size, height: size)
    let s = CGFloat(size) / 1024.0
    ctx.scaleBy(x: s, y: s)

    let bodyRect: CGRect
    let bodyPath: CGPath
    if fullBleed {
        bodyRect = CGRect(x: 0, y: 0, width: 1024, height: 1024)
        bodyPath = CGPath(rect: bodyRect, transform: nil)
    } else {
        bodyRect = CGRect(x: 100, y: 100, width: 824, height: 824)
        bodyPath = squirclePath(in: bodyRect, radius: 185)
    }

    // 1. Ambient Dock shadow (non-full-bleed only)
    if !fullBleed {
        ctx.saveGState()
        // In a vertically flipped bitmap context, positive CG shadow height offsets upward on screen;
        // negative offsets downward.
        ctx.setShadow(offset: CGSize(width: 0, height: -14 * s), blur: 22 * s, color: rgbaColor(0, 0, 0, 0.30))
        ctx.addPath(bodyPath)
        ctx.setFillColor(rgbaColor(0.05, 0.07, 0.10, 1.0))
        ctx.fillPath()
        ctx.restoreGState()
    }

    // 2. Clipped Liquid Obsidian base + optical glass lighting
    ctx.saveGState()
    ctx.addPath(bodyPath)
    ctx.clip()

    let baseGrad = makeGradient([
        (0.0, rgbaColor(0x2E / 255.0, 0x37 / 255.0, 0x48 / 255.0, 1.0)),
        (0.52, rgbaColor(0x19 / 255.0, 0x1F / 255.0, 0x2B / 255.0, 1.0)),
        (1.0, rgbaColor(0x0D / 255.0, 0x11 / 255.0, 0x18 / 255.0, 1.0)),
    ])
    ctx.drawLinearGradient(
        baseGrad,
        start: CGPoint(x: bodyRect.minX, y: bodyRect.minY),
        end: CGPoint(x: bodyRect.maxX, y: bodyRect.maxY),
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
    )

    // Top-left radial specular sheen
    let sheenCenter = CGPoint(x: bodyRect.minX + bodyRect.width * 0.22, y: bodyRect.minY + bodyRect.height * 0.14)
    let topSheen = makeGradient([
        (0.0, rgbaColor(1, 1, 1, 0.22)),
        (0.45, rgbaColor(0.84, 0.91, 1.0, 0.08)),
        (1.0, rgbaColor(1, 1, 1, 0.0)),
    ])
    ctx.drawRadialGradient(
        topSheen,
        startCenter: sheenCenter, startRadius: 0,
        endCenter: sheenCenter, endRadius: bodyRect.width * 0.72,
        options: [.drawsAfterEndLocation]
    )

    // Subtle cool-ice lower-right caustic reflection
    let iceCenter = CGPoint(x: bodyRect.minX + bodyRect.width * 0.82, y: bodyRect.minY + bodyRect.height * 0.86)
    let iceGlow = makeGradient([
        (0.0, rgbaColor(160 / 255.0, 196 / 255.0, 1.0, 0.14)),
        (0.6, rgbaColor(120 / 255.0, 165 / 255.0, 1.0, 0.04)),
        (1.0, rgbaColor(160 / 255.0, 196 / 255.0, 1.0, 0.0)),
    ])
    ctx.drawRadialGradient(
        iceGlow,
        startCenter: iceCenter, startRadius: 0,
        endCenter: iceCenter, endRadius: bodyRect.width * 0.62,
        options: [.drawsAfterEndLocation]
    )

    // Soft upper-edge glass sheen (feathered radial glow, no hard clip edge)
    let topGlowCenter = CGPoint(x: bodyRect.midX, y: bodyRect.minY - bodyRect.height * 0.08)
    let causticGrad = makeGradient([
        (0.0, rgbaColor(1, 1, 1, 0.16)),
        (0.45, rgbaColor(0.90, 0.94, 1.0, 0.06)),
        (1.0, rgbaColor(1, 1, 1, 0.0)),
    ])
    ctx.drawRadialGradient(
        causticGrad,
        startCenter: topGlowCenter, startRadius: 0,
        endCenter: topGlowCenter, endRadius: bodyRect.width * 0.68,
        options: [.drawsAfterEndLocation]
    )

    // Subtle frosted inner bevel rim (for non-full-bleed HIG squircle)
    if !fullBleed {
        ctx.saveGState()
        let innerRect = bodyRect.insetBy(dx: 1.5, dy: 1.5)
        let innerPath = squirclePath(in: innerRect, radius: 183.5)
        let bevelStroke = innerPath.copy(strokingWithWidth: 3.0, lineCap: .round, lineJoin: .round, miterLimit: 4)
        ctx.addPath(bevelStroke)
        ctx.clip()
        let bevelGrad = makeGradient([
            (0.0, rgbaColor(1, 1, 1, 0.38)),
            (0.35, rgbaColor(1, 1, 1, 0.14)),
            (0.75, rgbaColor(0.72, 0.84, 1.0, 0.08)),
            (1.0, rgbaColor(1, 1, 1, 0.14)),
        ])
        ctx.drawLinearGradient(
            bevelGrad,
            start: CGPoint(x: bodyRect.midX, y: bodyRect.minY),
            end: CGPoint(x: bodyRect.midX, y: bodyRect.maxY),
            options: []
        )
        ctx.restoreGState()
    }

    // 3. Unified Hero Magnifying Glass + F centered optically inside bodyRect
    // In 36x36 canonical space, the visual bbox of ring+handle is ~[3.2..33.2], centered at (18.2, 18.2).
    let glyphSpan: CGFloat = 30.0
    let glyphCenter = CGPoint(x: 18.2, y: 18.2)
    let targetGlyphSpan = bodyRect.width * (fullBleed ? 0.62 : 0.66)
    let glyphScale = targetGlyphSpan / glyphSpan

    ctx.saveGState()
    ctx.translateBy(x: bodyRect.midX, y: bodyRect.midY)
    ctx.scaleBy(x: glyphScale, y: glyphScale)
    ctx.translateBy(x: -glyphCenter.x, y: -glyphCenter.y)

    // 3a. Frosted crystal lens disc inside the ring
    ctx.saveGState()
    let innerLensRadius = GlyphMetrics.innerApertureRadius + 0.4
    let innerLensPath = GlyphMetrics.lensRingPath(center: GlyphMetrics.lensCenter, radius: innerLensRadius)
    ctx.addPath(innerLensPath)
    ctx.clip()

    let lensGrad = makeGradient([
        (0.0, rgbaColor(1, 1, 1, 0.22)),
        (0.55, rgbaColor(0.84, 0.91, 1.0, 0.09)),
        (1.0, rgbaColor(0.68, 0.80, 1.0, 0.03)),
    ])
    ctx.drawRadialGradient(
        lensGrad,
        startCenter: CGPoint(x: 11.4, y: 10.6), startRadius: 0,
        endCenter: CGPoint(x: 16.5, y: 16.8), endRadius: 15.0,
        options: [.drawsAfterEndLocation]
    )

    // Curved specular highlight arc along the upper-left inside edge of the lens
    let arcPath = CGMutablePath()
    arcPath.addArc(
        center: GlyphMetrics.lensCenter,
        radius: GlyphMetrics.innerApertureRadius - 1.15,
        startAngle: .pi * 1.02,
        endAngle: .pi * 1.56,
        clockwise: false
    )
    let arcStroke = arcPath.copy(strokingWithWidth: 0.65, lineCap: .round, lineJoin: .round, miterLimit: 4)
    ctx.addPath(arcStroke)
    ctx.clip()
    let arcGrad = makeGradient([
        (0.0, rgbaColor(1, 1, 1, 0.05)),
        (0.45, rgbaColor(1, 1, 1, 0.55)),
        (1.0, rgbaColor(1, 1, 1, 0.08)),
    ])
    ctx.drawLinearGradient(
        arcGrad,
        start: CGPoint(x: 6.8, y: 15.0),
        end: CGPoint(x: 15.0, y: 6.8),
        options: []
    )
    ctx.restoreGState()

    // 3b. Elevation drop shadow beneath the entire white-silver mark
    let silhouette = GlyphMetrics.combinedSilhouettePath(paused: false)
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -14 * s), blur: 28 * s, color: rgbaColor(0, 0, 0, 0.48))
    ctx.addPath(silhouette)
    ctx.setFillColor(rgbaColor(1, 1, 1, 1))
    ctx.fillPath()
    ctx.restoreGState()

    // 3c. Luminous vertical silver-white gradient fill across ring, handle, and F
    ctx.saveGState()
    ctx.addPath(silhouette)
    ctx.clip()
    let metalGrad = makeGradient([
        (0.0, rgbaColor(1.0, 1.0, 1.0, 1.0)),
        (0.55, rgbaColor(0xF0 / 255.0, 0xF4 / 255.0, 0xFA / 255.0, 1.0)),
        (1.0, rgbaColor(0xD8 / 255.0, 0xE1 / 255.0, 0xEE / 255.0, 1.0)),
    ])
    ctx.drawLinearGradient(
        metalGrad,
        start: CGPoint(x: 18.0, y: 3.0),
        end: CGPoint(x: 18.0, y: 33.5),
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
    )
    ctx.restoreGState()

    // Crisp micro-specular highlight on top of the glyph edge
    ctx.saveGState()
    let ringHighlight = GlyphMetrics.lensRingPath().copy(
        strokingWithWidth: GlyphMetrics.ringStroke,
        lineCap: .round,
        lineJoin: .round,
        miterLimit: 4
    )
    ctx.addPath(ringHighlight)
    ctx.clip()
    let rimGrad = makeGradient([
        (0.0, rgbaColor(1, 1, 1, 0.85)),
        (0.18, rgbaColor(1, 1, 1, 0.0)),
    ])
    ctx.drawLinearGradient(
        rimGrad,
        start: CGPoint(x: 15.2, y: 3.2),
        end: CGPoint(x: 15.2, y: 12.0),
        options: []
    )
    ctx.restoreGState()

    ctx.restoreGState() // glyph transform
    ctx.restoreGState() // squircle clip

    return ctx.makeImage()!
}

// MARK: - Multi-size Windows ICO encoder (PNG-in-ICO)

func writeICO(entries: [(size: Int, png: Data)], to url: URL) throws {
    var data = Data()
    func appendU16(_ v: UInt16) {
        var le = v.littleEndian
        withUnsafeBytes(of: &le) { data.append(contentsOf: $0) }
    }
    func appendU32(_ v: UInt32) {
        var le = v.littleEndian
        withUnsafeBytes(of: &le) { data.append(contentsOf: $0) }
    }

    appendU16(0) // reserved
    appendU16(1) // ICO type
    appendU16(UInt16(entries.count))

    var offset = UInt32(6 + entries.count * 16)
    for entry in entries {
        let dim = entry.size >= 256 ? UInt8(0) : UInt8(entry.size)
        data.append(dim)
        data.append(dim)
        data.append(0) // color count
        data.append(0) // reserved
        appendU16(1) // planes
        appendU16(32) // bit count
        appendU32(UInt32(entry.png.count))
        appendU32(offset)
        offset += UInt32(entry.png.count)
    }
    for entry in entries {
        data.append(entry.png)
    }
    try data.write(to: url, options: .atomic)
}

// MARK: - Preview Contact Sheet

func drawTintedTemplate(_ image: CGImage, color: CGColor, in rect: CGRect, on ctx: CGContext) {
    ctx.saveGState()
    // Flip image draw vertically because CGContext is top-down flipped while CGContext.draw expects bottom-up
    ctx.translateBy(x: rect.minX, y: rect.maxY)
    ctx.scaleBy(x: 1, y: -1)
    let localRect = CGRect(x: 0, y: 0, width: rect.width, height: rect.height)
    ctx.clip(to: localRect, mask: image)
    ctx.setFillColor(color)
    ctx.fill(localRect)
    ctx.restoreGState()
}

func drawCGImageFlipped(_ image: CGImage, in rect: CGRect, on ctx: CGContext) {
    ctx.saveGState()
    ctx.translateBy(x: rect.minX, y: rect.maxY)
    ctx.scaleBy(x: 1, y: -1)
    ctx.draw(image, in: CGRect(x: 0, y: 0, width: rect.width, height: rect.height))
    ctx.restoreGState()
}

func drawText(_ text: String, at point: CGPoint, size: CGFloat = 13, weight: NSFont.Weight = .medium, color: NSColor, on ctx: CGContext) {
    let nsCtx = NSGraphicsContext(cgContext: ctx, flipped: true)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = nsCtx
    let attrs: [NSAttributedString.Key: Any] = [
        .font: NSFont.systemFont(ofSize: size, weight: weight),
        .foregroundColor: color,
    ]
    (text as NSString).draw(at: point, withAttributes: attrs)
    NSGraphicsContext.restoreGraphicsState()
}

func applySweep(idle: CGImage, dim: CGImage, progress: Double) -> CGImage {
    let w = idle.width, h = idle.height
    let cs = CGColorSpaceCreateDeviceRGB()
    var idleBuf = [UInt8](repeating: 0, count: w * h * 4)
    var dimBuf = [UInt8](repeating: 0, count: w * h * 4)
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    CGContext(data: &idleBuf, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: info)!
        .draw(idle, in: CGRect(x: 0, y: 0, width: w, height: h))
    CGContext(data: &dimBuf, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: info)!
        .draw(dim, in: CGRect(x: 0, y: 0, width: w, height: h))
    var out = dimBuf
    for y in 0..<h {
        for x in 0..<w {
            let fx = Double(x) + 0.5 - Double(w) / 2.0
            let fy = Double(y) + 0.5 - Double(h) / 2.0
            var angle = atan2(fx, -fy) / (2.0 * .pi)
            if angle < 0 { angle += 1.0 }
            if angle < progress {
                let i = (y * w + x) * 4
                out[i] = idleBuf[i]
                out[i + 1] = idleBuf[i + 1]
                out[i + 2] = idleBuf[i + 2]
                out[i + 3] = idleBuf[i + 3]
            }
        }
    }
    let outCtx = CGContext(data: &out, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: info)!
    return outCtx.makeImage()!
}

func applyUpdateDot(base: CGImage) -> CGImage {
    let w = base.width, h = base.height
    let cs = CGColorSpaceCreateDeviceRGB()
    var buf = [UInt8](repeating: 0, count: w * h * 4)
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    CGContext(data: &buf, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: info)!
        .draw(base, in: CGRect(x: 0, y: 0, width: w, height: h))
    let scale = Double(w) / 18.0
    let cx = 15.0 * scale, cy = 3.0 * scale
    for y in 0..<h {
        for x in 0..<w {
            let dx = Double(x) + 0.5 - cx
            let dy = Double(y) + 0.5 - cy
            let d = (dx * dx + dy * dy).squareRoot()
            let i = (y * w + x) * 4
            if d <= 2.25 * scale {
                buf[i] = 255; buf[i + 1] = 59; buf[i + 2] = 48; buf[i + 3] = 255
            } else if d <= 3.5 * scale {
                buf[i] = 0; buf[i + 1] = 0; buf[i + 2] = 0; buf[i + 3] = 0
            }
        }
    }
    let outCtx = CGContext(data: &buf, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: info)!
    return outCtx.makeImage()!
}

func drawSiblingGlyphs(centerX x: CGFloat, centerY y: CGFloat, color: CGColor, on ctx: CGContext) {
    ctx.saveGState()
    ctx.setFillColor(color)
    ctx.setStrokeColor(color)
    // Solid dot
    ctx.fillEllipse(in: CGRect(x: x - 110, y: y - 5, width: 10, height: 10))
    // Minimal arc chevron
    let arc = CGMutablePath()
    arc.move(to: CGPoint(x: x - 72, y: y + 6))
    arc.addQuadCurve(to: CGPoint(x: x - 56, y: y + 6), control: CGPoint(x: x - 64, y: y - 12))
    ctx.addPath(arc)
    ctx.setLineWidth(2.6)
    ctx.setLineCap(.round)
    ctx.strokePath()
    // Four-point sparkle
    let sp = CGMutablePath()
    let sx = x - 28
    sp.move(to: CGPoint(x: sx, y: y - 8))
    sp.addQuadCurve(to: CGPoint(x: sx + 8, y: y), control: CGPoint(x: sx + 1.5, y: y - 1.5))
    sp.addQuadCurve(to: CGPoint(x: sx, y: y + 8), control: CGPoint(x: sx + 1.5, y: y + 1.5))
    sp.addQuadCurve(to: CGPoint(x: sx - 8, y: y), control: CGPoint(x: sx - 1.5, y: y + 1.5))
    sp.addQuadCurve(to: CGPoint(x: sx, y: y - 8), control: CGPoint(x: sx - 1.5, y: y - 1.5))
    ctx.addPath(sp)
    ctx.fillPath()
    ctx.restoreGState()
}

func drawMenuBarStrip(
    in rect: CGRect,
    dark: Bool,
    idle: CGImage,
    dim: CGImage,
    paused: CGImage,
    on ctx: CGContext
) {
    let pill = CGPath(roundedRect: rect, cornerWidth: rect.height * 0.5, cornerHeight: rect.height * 0.5, transform: nil)
    ctx.saveGState()
    ctx.addPath(pill)
    ctx.clip()
    if dark {
        let g = makeGradient([
            (0.0, rgbaColor(0.35, 0.42, 0.50, 1)),
            (0.45, rgbaColor(0.48, 0.36, 0.28, 1)),
            (1.0, rgbaColor(0.24, 0.30, 0.38, 1)),
        ])
        ctx.drawLinearGradient(g, start: CGPoint(x: rect.minX, y: rect.midY), end: CGPoint(x: rect.maxX, y: rect.midY), options: [])
    } else {
        let g = makeGradient([
            (0.0, rgbaColor(0.92, 0.94, 0.96, 1)),
            (1.0, rgbaColor(0.84, 0.87, 0.91, 1)),
        ])
        ctx.drawLinearGradient(g, start: CGPoint(x: rect.minX, y: rect.minY), end: CGPoint(x: rect.minX, y: rect.maxY), options: [])
    }
    ctx.restoreGState()

    let fg = dark ? rgbaColor(1, 1, 1, 0.96) : rgbaColor(0.08, 0.08, 0.09, 0.92)
    let sweep = applySweep(idle: idle, dim: dim, progress: 0.5)
    let dotted = applyUpdateDot(base: idle)

    // Left group: simulated native 18pt / 36px@2x menu bar placement
    drawSiblingGlyphs(centerX: rect.minX + 165, centerY: rect.midY, color: fg, on: ctx)
    let iconSize: CGFloat = 18
    let baseY = rect.midY - iconSize * 0.5
    drawTintedTemplate(idle, color: fg, in: CGRect(x: rect.minX + 162, y: baseY, width: iconSize, height: iconSize), on: ctx)
    drawTintedTemplate(sweep, color: fg, in: CGRect(x: rect.minX + 206, y: baseY, width: iconSize, height: iconSize), on: ctx)
    drawTintedTemplate(paused, color: fg, in: CGRect(x: rect.minX + 250, y: baseY, width: iconSize, height: iconSize), on: ctx)
    drawTintedTemplate(dotted, color: fg, in: CGRect(x: rect.minX + 294, y: baseY, width: iconSize, height: iconSize), on: ctx)

    let textNS = dark ? NSColor(white: 1.0, alpha: 0.92) : NSColor(white: 0.08, alpha: 0.88)
    drawText("18pt (@2x = 36px): Idle / 50% / Paused / Update", at: CGPoint(x: rect.minX + 340, y: rect.midY - 8), size: 13, color: textNS, on: ctx)
}

func renderPreviewSheet(
    idle: CGImage,
    dim: CGImage,
    paused: CGImage,
    dockIcon: CGImage,
    fullBleedIcon: CGImage,
    to path: String
) throws {
    let W = 1400, H = 940
    let ctx = makeContext(width: W, height: H)
    ctx.setFillColor(rgbaColor(0.95, 0.96, 0.975, 1))
    ctx.fill(CGRect(x: 0, y: 0, width: W, height: H))

    drawText("Findex Icon Redesign — Monochrome Menu Bar Template + Liquid Obsidian App Icon", at: CGPoint(x: 40, y: 26), size: 22, weight: .semibold, color: NSColor(white: 0.1, alpha: 1), on: ctx)

    // Band 1: Dark wallpaper menu bar
    drawText("Menu Bar Template — Dark Wallpaper (white via alpha)", at: CGPoint(x: 40, y: 74), size: 13, weight: .medium, color: NSColor(white: 0.35, alpha: 1), on: ctx)
    drawMenuBarStrip(in: CGRect(x: 40, y: 98, width: 760, height: 42), dark: true, idle: idle, dim: dim, paused: paused, on: ctx)

    // 4x magnified dark inspection cards
    let sweep = applySweep(idle: idle, dim: dim, progress: 0.5)
    let dotted = applyUpdateDot(base: idle)
    let states: [(String, CGImage, Bool)] = [
        ("Idle 4x", idle, false),
        ("Dim 4x (34.5%)", dim, false),
        ("Sweep 50% 4x", sweep, false),
        ("Paused 4x", paused, false),
        ("Update Dot 4x", dotted, true),
    ]
    for (i, st) in states.enumerated() {
        let bx = 830 + CGFloat(i) * 106
        let box = CGRect(x: bx, y: 74, width: 92, height: 92)
        ctx.addPath(CGPath(roundedRect: box, cornerWidth: 16, cornerHeight: 16, transform: nil))
        ctx.setFillColor(rgbaColor(0.14, 0.17, 0.24, 1))
        ctx.fillPath()
        let r = CGRect(x: box.midX - 36, y: box.midY - 36, width: 72, height: 72)
        if st.2 {
            // Render red dot un-tinted using pixel compositing over white template base
            let cs = CGColorSpaceCreateDeviceRGB()
            var baseBuf = [UInt8](repeating: 0, count: 36 * 36 * 4)
            CGContext(data: &baseBuf, width: 36, height: 36, bitsPerComponent: 8, bytesPerRow: 36 * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
                .draw(dotted, in: CGRect(x: 0, y: 0, width: 36, height: 36))
            for p in stride(from: 0, to: baseBuf.count, by: 4) {
                if baseBuf[p + 3] > 0 && baseBuf[p] == 0 && baseBuf[p + 1] == 0 && baseBuf[p + 2] == 0 {
                    baseBuf[p] = baseBuf[p + 3]
                    baseBuf[p + 1] = baseBuf[p + 3]
                    baseBuf[p + 2] = baseBuf[p + 3]
                }
            }
            let whiteDot = CGContext(data: &baseBuf, width: 36, height: 36, bitsPerComponent: 8, bytesPerRow: 36 * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!.makeImage()!
            drawCGImageFlipped(whiteDot, in: r, on: ctx)
        } else {
            drawTintedTemplate(st.1, color: rgbaColor(1, 1, 1, 0.96), in: r, on: ctx)
        }
        drawText(st.0, at: CGPoint(x: bx + 6, y: 170), size: 11, color: NSColor(white: 0.35, alpha: 1), on: ctx)
    }

    // Band 2: Light macOS menu bar
    drawText("Menu Bar Template — Light Menu Bar (black via alpha)", at: CGPoint(x: 40, y: 204), size: 13, weight: .medium, color: NSColor(white: 0.35, alpha: 1), on: ctx)
    drawMenuBarStrip(in: CGRect(x: 40, y: 228, width: 760, height: 42), dark: false, idle: idle, dim: dim, paused: paused, on: ctx)

    for (i, st) in states.enumerated() {
        let bx = 830 + CGFloat(i) * 106
        let box = CGRect(x: bx, y: 204, width: 92, height: 92)
        ctx.addPath(CGPath(roundedRect: box, cornerWidth: 16, cornerHeight: 16, transform: nil))
        ctx.setFillColor(rgbaColor(0.90, 0.92, 0.95, 1))
        ctx.fillPath()
        let r = CGRect(x: box.midX - 36, y: box.midY - 36, width: 72, height: 72)
        if st.2 {
            drawCGImageFlipped(dotted, in: r, on: ctx)
        } else {
            drawTintedTemplate(st.1, color: rgbaColor(0.08, 0.08, 0.09, 0.92), in: r, on: ctx)
        }
        drawText(st.0, at: CGPoint(x: bx + 6, y: 300), size: 11, color: NSColor(white: 0.35, alpha: 1), on: ctx)
    }

    // Band 3: App Main Icon on Light & Dark cards
    let lightCard = CGRect(x: 40, y: 356, width: 640, height: 540)
    ctx.addPath(CGPath(roundedRect: lightCard, cornerWidth: 26, cornerHeight: 26, transform: nil))
    ctx.setFillColor(rgbaColor(1, 1, 1, 1))
    ctx.fillPath()
    drawText("App Main Icon — Light Backdrop", at: CGPoint(x: 70, y: 382), size: 15, weight: .semibold, color: NSColor(white: 0.12, alpha: 1), on: ctx)

    drawCGImageFlipped(dockIcon, in: CGRect(x: 80, y: 430, width: 256, height: 256), on: ctx)
    drawText("Dock HIG Squircle (256px)", at: CGPoint(x: 116, y: 696), size: 12, color: NSColor(white: 0.4, alpha: 1), on: ctx)

    drawCGImageFlipped(dockIcon, in: CGRect(x: 380, y: 454, width: 128, height: 128), on: ctx)
    drawText("128px", at: CGPoint(x: 425, y: 590), size: 12, color: NSColor(white: 0.4, alpha: 1), on: ctx)

    drawCGImageFlipped(dockIcon, in: CGRect(x: 545, y: 486, width: 64, height: 64), on: ctx)
    drawText("64px", at: CGPoint(x: 561, y: 558), size: 12, color: NSColor(white: 0.4, alpha: 1), on: ctx)

    // In-app full-bleed rounded-[18px] simulation
    let fullClipLight = CGPath(roundedRect: CGRect(x: 380, y: 650, width: 128, height: 128), cornerWidth: 36, cornerHeight: 36, transform: nil)
    ctx.saveGState(); ctx.addPath(fullClipLight); ctx.clip()
    drawCGImageFlipped(fullBleedIcon, in: CGRect(x: 380, y: 650, width: 128, height: 128), on: ctx)
    ctx.restoreGState()
    drawText("In-App Full-Bleed (128px)", at: CGPoint(x: 368, y: 786), size: 12, color: NSColor(white: 0.4, alpha: 1), on: ctx)

    let fullClipLightSmall = CGPath(roundedRect: CGRect(x: 545, y: 682, width: 64, height: 64), cornerWidth: 18, cornerHeight: 18, transform: nil)
    ctx.saveGState(); ctx.addPath(fullClipLightSmall); ctx.clip()
    drawCGImageFlipped(fullBleedIcon, in: CGRect(x: 545, y: 682, width: 64, height: 64), on: ctx)
    ctx.restoreGState()
    drawText("64px", at: CGPoint(x: 561, y: 754), size: 12, color: NSColor(white: 0.4, alpha: 1), on: ctx)

    let darkCard = CGRect(x: 720, y: 356, width: 640, height: 540)
    ctx.addPath(CGPath(roundedRect: darkCard, cornerWidth: 26, cornerHeight: 26, transform: nil))
    ctx.setFillColor(rgbaColor(0.067, 0.086, 0.133, 1))
    ctx.fillPath()
    drawText("App Main Icon — Dark Backdrop", at: CGPoint(x: 750, y: 382), size: 15, weight: .semibold, color: NSColor(white: 0.94, alpha: 1), on: ctx)

    drawCGImageFlipped(dockIcon, in: CGRect(x: 760, y: 430, width: 256, height: 256), on: ctx)
    drawText("Dock HIG Squircle (256px)", at: CGPoint(x: 796, y: 696), size: 12, color: NSColor(white: 0.65, alpha: 1), on: ctx)

    drawCGImageFlipped(dockIcon, in: CGRect(x: 1060, y: 454, width: 128, height: 128), on: ctx)
    drawText("128px", at: CGPoint(x: 1105, y: 590), size: 12, color: NSColor(white: 0.65, alpha: 1), on: ctx)

    drawCGImageFlipped(dockIcon, in: CGRect(x: 1225, y: 486, width: 64, height: 64), on: ctx)
    drawText("64px", at: CGPoint(x: 1241, y: 558), size: 12, color: NSColor(white: 0.65, alpha: 1), on: ctx)

    let fullClipDark = CGPath(roundedRect: CGRect(x: 1060, y: 650, width: 128, height: 128), cornerWidth: 36, cornerHeight: 36, transform: nil)
    ctx.saveGState(); ctx.addPath(fullClipDark); ctx.clip()
    drawCGImageFlipped(fullBleedIcon, in: CGRect(x: 1060, y: 650, width: 128, height: 128), on: ctx)
    ctx.restoreGState()
    drawText("In-App Full-Bleed (128px)", at: CGPoint(x: 1048, y: 786), size: 12, color: NSColor(white: 0.65, alpha: 1), on: ctx)

    let fullClipDarkSmall = CGPath(roundedRect: CGRect(x: 1225, y: 682, width: 64, height: 64), cornerWidth: 18, cornerHeight: 18, transform: nil)
    ctx.saveGState(); ctx.addPath(fullClipDarkSmall); ctx.clip()
    drawCGImageFlipped(fullBleedIcon, in: CGRect(x: 1225, y: 682, width: 64, height: 64), on: ctx)
    ctx.restoreGState()
    drawText("64px", at: CGPoint(x: 1241, y: 754), size: 12, color: NSColor(white: 0.65, alpha: 1), on: ctx)

    try writePNG(ctx.makeImage()!, to: URL(fileURLWithPath: path))
}

// MARK: - Main Execution

let trayIdle = renderTrayIcon(size: 36, alpha: 1.0, paused: false)
let trayDim = renderTrayIcon(size: 36, alpha: 0.345, paused: false)
let trayPaused = renderTrayIcon(size: 36, alpha: 1.0, paused: true)

try writePNG(trayIdle, to: tauriIconsDir.appendingPathComponent("tray.png"))
try writePNG(trayDim, to: tauriIconsDir.appendingPathComponent("tray-dim.png"))
try writePNG(trayPaused, to: tauriIconsDir.appendingPathComponent("tray-paused.png"))

let icon512 = renderAppIcon(size: 512, fullBleed: false)
let icon256 = renderAppIcon(size: 256, fullBleed: false)
let icon128 = renderAppIcon(size: 128, fullBleed: false)
let icon48 = renderAppIcon(size: 48, fullBleed: false)
let icon32 = renderAppIcon(size: 32, fullBleed: false)
let icon16 = renderAppIcon(size: 16, fullBleed: false)
// Rendered at up to 64pt/px in-app; 256x256 keeps 4x Retina crispness while saving ~1.15 MB in the bundled binary.
let iconFull256 = renderAppIcon(size: 256, fullBleed: true)

try writePNG(icon512, to: tauriIconsDir.appendingPathComponent("icon.png"))
try writePNG(icon256, to: tauriIconsDir.appendingPathComponent("128x128@2x.png"))
try writePNG(icon128, to: tauriIconsDir.appendingPathComponent("128x128.png"))
try writePNG(icon32, to: tauriIconsDir.appendingPathComponent("32x32.png"))

let frontendIconURL = frontendPublicDir.appendingPathComponent("findex-app-icon.png")
try writePNG(iconFull256, to: frontendIconURL)
let macFullIconURL = macResourcesDir.appendingPathComponent("findex-app-icon.png")
if fm.fileExists(atPath: macFullIconURL.path) { try fm.removeItem(at: macFullIconURL) }
try fm.copyItem(at: frontendIconURL, to: macFullIconURL)

try writeICO(
    entries: [
        (16, pngData(from: icon16)),
        (32, pngData(from: icon32)),
        (48, pngData(from: icon48)),
        (128, pngData(from: icon128)),
        (256, pngData(from: icon256)),
    ],
    to: tauriIconsDir.appendingPathComponent("icon.ico")
)

// Compile multi-resolution macOS .icns via /usr/bin/iconutil
let tmpRoot = fm.temporaryDirectory.appendingPathComponent("findex-iconset-\(UUID().uuidString)")
let iconsetDir = tmpRoot.appendingPathComponent("Findex.iconset")
try fm.createDirectory(at: iconsetDir, withIntermediateDirectories: true)
defer { try? fm.removeItem(at: tmpRoot) }

let iconsetSpecs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]
for (name, sz) in iconsetSpecs {
    let img = renderAppIcon(size: sz, fullBleed: false)
    try writePNG(img, to: iconsetDir.appendingPathComponent(name))
}

let tauriIcns = tauriIconsDir.appendingPathComponent("icon.icns")
let proc = Process()
proc.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
proc.arguments = ["-c", "icns", iconsetDir.path, "-o", tauriIcns.path]
try proc.run()
proc.waitUntilExit()
precondition(proc.terminationStatus == 0, "iconutil failed with status \(proc.terminationStatus)")

let macIcns = macResourcesDir.appendingPathComponent("Findex.icns")
if fm.fileExists(atPath: macIcns.path) { try fm.removeItem(at: macIcns) }
try fm.copyItem(at: tauriIcns, to: macIcns)

if let previewSheetPath, !previewSheetPath.isEmpty {
    try fm.createDirectory(
        at: URL(fileURLWithPath: previewSheetPath).deletingLastPathComponent(),
        withIntermediateDirectories: true
    )
    try renderPreviewSheet(
        idle: trayIdle,
        dim: trayDim,
        paused: trayPaused,
        dockIcon: icon512,
        fullBleedIcon: iconFull256,
        to: previewSheetPath
    )
    print("Preview sheet written to: \(previewSheetPath)")
}

print("Generated Findex icons successfully.")
