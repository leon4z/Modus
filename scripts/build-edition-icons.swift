// Purpose: Render size-specific macOS edition badges for packages or the unbundled Dock.
import AppKit
import SwiftUI

let fm = FileManager.default
let dock = CommandLine.arguments.dropFirst().contains("--dock")
let icons = URL(fileURLWithPath: "src-tauri/icons", isDirectory: true)
let base = NSImage(contentsOf: icons.appendingPathComponent("icon.png"))!
let temp = URL(fileURLWithPath: "local/sandbox", isDirectory: true)
    .appendingPathComponent("edition-icons-" + UUID().uuidString)
try fm.createDirectory(at: temp, withIntermediateDirectories: true)
defer { try? fm.removeItem(at: temp) }

func drawDockBase(_ context: CGContext, factor: CGFloat) {
    // Match the system-rendered Modus.app margins, snapped to whole pixels at small sizes.
    let inset = floor((factor < 1 ? 48 : 50) * factor) / factor
    let bounds = CGRect(x: 0, y: 0, width: 512, height: 512).insetBy(dx: inset, dy: inset)
    let outline = RoundedRectangle(cornerRadius: bounds.width * 0.26, style: .continuous)
        .path(in: bounds).cgPath
    context.saveGState()
    context.setShadow(offset: CGSize(width: 0, height: -6 * factor), blur: 12 * factor,
                      color: NSColor.black.withAlphaComponent(0.24).cgColor)
    context.addPath(outline)
    context.fillPath()
    context.restoreGState()

    context.saveGState()
    context.addPath(outline)
    context.clip()
    base.draw(in: bounds)
    context.restoreGState()
}

func draw(_ title: String, _ tint: NSColor, points: Int, scale: Int) throws -> Data {
    let pixels = points * scale
    let image = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    defer { NSGraphicsContext.restoreGraphicsState() }
    let ctx = NSGraphicsContext(bitmapImageRep: image)!
    NSGraphicsContext.current = ctx
    ctx.imageInterpolation = .high
    let factor = CGFloat(pixels) / 512
    ctx.cgContext.scaleBy(x: factor, y: factor)
    if dock {
        ctx.cgContext.clear(CGRect(x: 0, y: 0, width: 512, height: 512))
        drawDockBase(ctx.cgContext, factor: factor)
        // Keep the badge legible at Dock sizes and outside the base's clipping path.
        ctx.cgContext.translateBy(x: 20, y: 24)
        ctx.cgContext.scaleBy(x: 0.92, y: 0.92)
    } else {
        base.draw(in: NSRect(x: 0, y: 0, width: 512, height: 512))
    }
    let small = points <= 64
    let badge = small ? NSRect(x: 296, y: 12, width: 204, height: 185)
                      : NSRect(x: title == "Preview" ? 183 : 292, y: 19,
                               width: title == "Preview" ? 313 : 204, height: 117)
    let radius: CGFloat = small ? 58 : 42
    let path = NSBezierPath(roundedRect: badge, xRadius: radius, yRadius: radius)
    tint.setFill()
    path.fill()
    NSColor.white.withAlphaComponent(0.95).setStroke()
    path.lineWidth = small ? 12 : 7
    path.stroke()
    let label = (small ? String(title.prefix(1)) : title) as NSString
    let attrs: [NSAttributedString.Key: Any] = [
        .font: NSFont.systemFont(ofSize: small ? 144 : 66, weight: .bold),
        .foregroundColor: NSColor.white
    ]
    let size = label.size(withAttributes: attrs)
    label.draw(at: NSPoint(x: badge.midX - size.width/2, y: badge.midY - size.height/2 + 2),
               withAttributes: attrs)
    ctx.flushGraphics()
    if dock {
        let last = pixels - 1
        let corners = [(0, 0), (0, last), (last, 0), (last, last)]
        precondition(corners.allSatisfy { image.colorAt(x: $0.0, y: $0.1)?.alphaComponent == 0 }
            && image.colorAt(x: pixels / 2, y: pixels / 2)?.alphaComponent == 1,
            "Invalid Dock mask for \(title) at \(pixels)px")
    }
    return image.representation(using: .png, properties: [:])!
}

for (title, color) in [
    ("Preview", NSColor(srgbRed: 0.07, green: 0.36, blue: 0.89, alpha: 1)),
    ("Dev", NSColor(srgbRed: 0.86, green: 0.32, blue: 0.025, alpha: 1))
] {
    let name = title.lowercased() + (dock ? "-dock" : "")
    let folder = temp.appendingPathComponent(name + ".iconset")
    try fm.createDirectory(at: folder, withIntermediateDirectories: false)
    for points in [16, 32, 128, 256, 512] {
        for scale in [1, 2] {
            let png = try draw(title, color, points: points, scale: scale)
            let suffix = scale == 1 ? "" : "@2x"
            try png.write(to: folder.appendingPathComponent("icon_\(points)x\(points)\(suffix).png"))
            if points == 128 && scale == 1 { try png.write(to: icons.appendingPathComponent(name + ".png")) }
        }
    }
    let tool = Process()
    tool.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
    tool.arguments = ["-c", "icns", folder.path, "-o", icons.appendingPathComponent(name + ".icns").path]
    try tool.run()
    tool.waitUntilExit()
    if tool.terminationStatus != 0 { exit(tool.terminationStatus) }
}
