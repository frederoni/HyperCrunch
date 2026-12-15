// Draws the app icon. Run from the repo root: swift macos/make-icon.swift assets/icon.png
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

func color(_ hex: UInt32) -> CGColor {
    CGColor(
        srgbRed: CGFloat((hex >> 16) & 0xff) / 255,
        green: CGFloat((hex >> 8) & 0xff) / 255,
        blue: CGFloat(hex & 0xff) / 255,
        alpha: 1)
}

let size = 1024
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(
    data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0, space: space,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!

// The macOS icon shape: an 824 pt rounded square inside a 1024 pt canvas.
let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
ctx.addPath(CGPath(roundedRect: tile, cornerWidth: 185, cornerHeight: 185, transform: nil))
ctx.clip()
let gradient = CGGradient(
    colorsSpace: space, colors: [color(0x4a3aa8), color(0x17122f)] as CFArray, locations: [0, 1])!
ctx.drawLinearGradient(
    gradient, start: CGPoint(x: 512, y: 924), end: CGPoint(x: 512, y: 100), options: [])

// An equals sign: the white bar is what you type, the orange bar is the result.
func bar(centerY: CGFloat, _ fill: CGColor) {
    let r = CGRect(x: 512 - 220, y: centerY - 50, width: 440, height: 100)
    ctx.addPath(CGPath(roundedRect: r, cornerWidth: 50, cornerHeight: 50, transform: nil))
    ctx.setFillColor(fill)
    ctx.fillPath()
}
bar(centerY: 512 + 95, color(0xffffff))
bar(centerY: 512 - 95, color(0xff9f1c))

let url = URL(fileURLWithPath: CommandLine.arguments[1])
let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil)!
CGImageDestinationAddImage(dest, ctx.makeImage()!, nil)
precondition(CGImageDestinationFinalize(dest))
