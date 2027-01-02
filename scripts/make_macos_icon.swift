// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import AppKit
import CoreGraphics
import Foundation

/// Renders an opaque, full-bleed square Beonux Terminal icon PNG at `size × size` pixels.
/// Uses the Beonux Dusk ground (#0D0D18), pure white prompt chevron (`>`), and Dusk accent cursor (`_`).
private func renderIconPNG(size: Int) throws -> Data {
    guard let context = CGContext(
        data: nil,
        width: size,
        height: size,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    ) else {
        throw NSError(domain: "BeonuxTerminalIcon", code: 1)
    }

    let full = CGFloat(size)
    // Opaque full-bleed Beonux Dusk ground (#0D0D18); macOS applies the squircle mask.
    context.setFillColor(red: 13.0 / 255.0, green: 13.0 / 255.0, blue: 24.0 / 255.0, alpha: 1.0)
    context.fill(CGRect(x: 0, y: 0, width: full, height: full))

    // Subtle Dusk bezel frame inset by golden ratio margin (13% of canvas).
    let inset = full * 0.13
    let frameRect = CGRect(x: inset, y: inset, width: full - inset * 2.0, height: full - inset * 2.0)
    let framePath = CGPath(
        roundedRect: frameRect,
        cornerWidth: full * 0.08,
        cornerHeight: full * 0.08,
        transform: nil
    )
    context.setFillColor(red: 22.0 / 255.0, green: 22.0 / 255.0, blue: 38.0 / 255.0, alpha: 1.0)
    context.addPath(framePath)
    context.fillPath()

    // Prompt chevron `>` in pure white (#FFFFFF).
    let strokeWidth = max(1.5, full * 0.068)
    context.setStrokeColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 1.0)
    context.setLineWidth(strokeWidth)
    context.setLineCap(.round)
    context.setLineJoin(.round)

    let chevLeft = full * 0.28
    let chevMid = full * 0.46
    let chevTop = full * 0.64
    let chevCenterY = full * 0.50
    let chevBottom = full * 0.36

    context.beginPath()
    context.move(to: CGPoint(x: chevLeft, y: chevTop))
    context.addLine(to: CGPoint(x: chevMid, y: chevCenterY))
    context.addLine(to: CGPoint(x: chevLeft, y: chevBottom))
    context.strokePath()

    // Cursor underscore `_` in Beonux Dusk accent (#82A8FF).
    let barRect = CGRect(
        x: full * 0.53,
        y: chevBottom - strokeWidth * 0.45,
        width: full * 0.21,
        height: strokeWidth * 0.92
    )
    let barPath = CGPath(
        roundedRect: barRect,
        cornerWidth: strokeWidth * 0.45,
        cornerHeight: strokeWidth * 0.45,
        transform: nil
    )
    context.setFillColor(red: 130.0 / 255.0, green: 168.0 / 255.0, blue: 255.0 / 255.0, alpha: 1.0)
    context.addPath(barPath)
    context.fillPath()

    guard let image = context.makeImage() else {
        throw NSError(domain: "BeonuxTerminalIcon", code: 2)
    }
    let rep = NSBitmapImageRep(cgImage: image)
    guard let png = rep.representation(using: .png, properties: [:]) else {
        throw NSError(domain: "BeonuxTerminalIcon", code: 3)
    }
    return png
}

private func bigEndianUInt32(_ value: UInt32) -> Data {
    var big = value.bigEndian
    return Data(bytes: &big, count: 4)
}

guard CommandLine.arguments.count == 2 else {
    fputs("Usage: make_macos_icon <output.icns>\n", stderr)
    Foundation.exit(EXIT_FAILURE)
}

let chunks: [(String, Int)] = [
    ("icp4", 16),
    ("icp5", 32),
    ("ic11", 32),
    ("icp6", 64),
    ("ic12", 64),
    ("ic07", 128),
    ("ic13", 256),
    ("ic08", 256),
    ("ic14", 512),
    ("ic09", 512),
    ("ic10", 1024),
]

var body = Data()
for (code, pixels) in chunks {
    let png = try renderIconPNG(size: pixels)
    body.append(Data(code.utf8))
    body.append(bigEndianUInt32(UInt32(8 + png.count)))
    body.append(png)
}

var icns = Data("icns".utf8)
icns.append(bigEndianUInt32(UInt32(8 + body.count)))
icns.append(body)

let outputURL = URL(fileURLWithPath: CommandLine.arguments[1])
try icns.write(to: outputURL)
