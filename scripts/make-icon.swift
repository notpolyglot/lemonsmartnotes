// Renders the LemonSmartNotes app icon: a lemon-yellow notepad with a ticked
// checkbox and a leaf, on the Lemon collection's Mediterranean-blue tile.
//
// Usage:
//   swift scripts/make-icon.swift <output-dir>            → <output-dir>/AppIcon.iconset
//   swift scripts/make-icon.swift <output-dir> --preview  → also <output-dir>/icon-preview.png (1024px)
import AppKit

let args = CommandLine.arguments
let out = URL(fileURLWithPath: args.count > 1 ? args[1] : "target")
let wantPreview = args.contains("--preview")

func color(_ hex: UInt32, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255, alpha: a)
}

func shadow(_ c: NSColor, blur: CGFloat, y: CGFloat) {
    let s = NSShadow()
    s.shadowColor = c
    s.shadowBlurRadius = blur
    s.shadowOffset = NSSize(width: 0, height: y)
    s.set()
}

/// The shared Lemon tile: Mediterranean-blue gradient with a soft top highlight.
func drawTile() {
    let tile = NSRect(x: 100, y: 100, width: 824, height: 824)
    let path = NSBezierPath(roundedRect: tile, xRadius: 185, yRadius: 185)
    NSGraphicsContext.saveGraphicsState()
    shadow(color(0x000000, 0.28), blur: 28, y: -12)
    color(0x2F86D6).setFill()
    path.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSGradient(colors: [color(0x6CC6F5), color(0x2F86D6), color(0x1F63B8)],
               atLocations: [0, 0.55, 1], colorSpace: .sRGB)!.draw(in: path, angle: -90)
    NSGraphicsContext.saveGraphicsState()
    path.addClip()
    NSGradient(colors: [color(0xFFFFFF, 0.28), color(0xFFFFFF, 0)])!
        .draw(in: NSRect(x: 100, y: 600, width: 824, height: 324), angle: -90)
    NSGraphicsContext.restoreGraphicsState()
}

/// The shared Lemon leaf, centred at `at`, rotated by `deg`.
func drawLeaf(at: NSPoint, deg: CGFloat, scale: CGFloat = 1) {
    NSGraphicsContext.saveGraphicsState()
    let xf = NSAffineTransform()
    xf.translateX(by: at.x, yBy: at.y)
    xf.rotate(byDegrees: deg)
    xf.scale(by: scale)
    xf.concat()
    let leaf = NSBezierPath()
    leaf.move(to: NSPoint(x: -120, y: 0))
    leaf.curve(to: NSPoint(x: 120, y: 0), controlPoint1: NSPoint(x: -60, y: 92), controlPoint2: NSPoint(x: 70, y: 82))
    leaf.curve(to: NSPoint(x: -120, y: 0), controlPoint1: NSPoint(x: 70, y: -82), controlPoint2: NSPoint(x: -60, y: -92))
    leaf.close()
    shadow(color(0x0B3D1A, 0.35), blur: 14, y: -6)
    color(0x3FA34D).setFill()
    leaf.fill()
    NSGradient(colors: [color(0x7DD36B), color(0x2E8B3E)])!.draw(in: leaf, angle: -70)
    let vein = NSBezierPath()
    vein.move(to: NSPoint(x: -105, y: 0))
    vein.curve(to: NSPoint(x: 105, y: 4), controlPoint1: NSPoint(x: -30, y: 10), controlPoint2: NSPoint(x: 40, y: 10))
    vein.lineWidth = 7
    vein.lineCapStyle = .round
    color(0xD9F5C8, 0.75).setStroke()
    vein.stroke()
    NSGraphicsContext.restoreGraphicsState()
}

func drawIcon() {
    drawTile()

    // Leaf peeking out behind the top-right of the pad.
    drawLeaf(at: NSPoint(x: 690, y: 800), deg: 30)

    // Notepad.
    let pad = NSRect(x: 252, y: 200, width: 520, height: 610)
    let padPath = NSBezierPath(roundedRect: pad, xRadius: 52, yRadius: 52)
    NSGraphicsContext.saveGraphicsState()
    shadow(color(0x0B2A5C, 0.38), blur: 26, y: -12)
    color(0xFFF3B0).setFill()
    padPath.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSGradient(colors: [color(0xFFF8D2), color(0xFFEB8A)])!.draw(in: padPath, angle: -90)

    // Lemon-yellow header band.
    NSGraphicsContext.saveGraphicsState()
    padPath.addClip()
    let band = NSRect(x: pad.minX, y: pad.maxY - 130, width: pad.width, height: 130)
    NSGradient(colors: [color(0xFFD23F), color(0xF5B800)])!.draw(in: band, angle: -90)
    color(0xE09A00, 0.55).setFill()
    NSBezierPath(rect: NSRect(x: pad.minX, y: band.minY - 6, width: pad.width, height: 6)).fill()
    NSGraphicsContext.restoreGraphicsState()

    // Ruled lines.
    color(0xE2B84A, 0.55).setStroke()
    for i in 0..<5 {
        let y = band.minY - 92 - CGFloat(i) * 78
        let line = NSBezierPath()
        line.move(to: NSPoint(x: pad.minX + 150, y: y))
        line.line(to: NSPoint(x: pad.maxX - 56, y: y))
        line.lineWidth = 10
        line.lineCapStyle = .round
        line.stroke()
    }

    // Ticked checkbox on the first line, open circles on the next two.
    let firstY = band.minY - 92
    for i in 0..<3 {
        let c = NSPoint(x: pad.minX + 92, y: firstY - CGFloat(i) * 78 + 4)
        let ring = NSBezierPath(ovalIn: NSRect(x: c.x - 26, y: c.y - 26, width: 52, height: 52))
        if i == 0 {
            color(0x3FA34D).setFill()
            ring.fill()
            let tick = NSBezierPath()
            tick.move(to: NSPoint(x: c.x - 13, y: c.y + 1))
            tick.line(to: NSPoint(x: c.x - 3, y: c.y - 10))
            tick.line(to: NSPoint(x: c.x + 15, y: c.y + 12))
            tick.lineWidth = 9
            tick.lineCapStyle = .round
            tick.lineJoinStyle = .round
            color(0xFFFFFF).setStroke()
            tick.stroke()
        } else {
            ring.lineWidth = 8
            color(0xD9A520, 0.8).setStroke()
            ring.stroke()
        }
    }
}

func render(_ px: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = ctx
    ctx.imageInterpolation = .high
    ctx.cgContext.scaleBy(x: CGFloat(px) / 1024, y: CGFloat(px) / 1024)
    drawIcon()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let iconset = out.appendingPathComponent("AppIcon.iconset")
try? FileManager.default.removeItem(at: iconset)
try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    try render(base).write(to: iconset.appendingPathComponent("icon_\(base)x\(base).png"))
    try render(base * 2).write(to: iconset.appendingPathComponent("icon_\(base)x\(base)@2x.png"))
}
if wantPreview {
    try render(1024).write(to: out.appendingPathComponent("icon-preview.png"))
}
print(iconset.path)
