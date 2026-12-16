// Image work for scripts/verify that the shell cannot do. A native menu has no
// accessibility tree that cua-driver can reach, so a row is found by reading
// its text; and a menu window's capture has a wide transparent margin for its
// shadow, which is cut away.
//
//   find IMAGE LABEL
//     Prints "X Y", the centre of the first line of text containing LABEL, in
//     IMAGE's pixels from its top left. Exits 1 when no line contains it.
//   trim IMAGE OUT
//     Writes OUT as PNG: IMAGE cut to its opaque pixels plus a 16-pixel margin.
//
// Exits 2 on an error. Run it with `swift menu-image.swift ...`.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers
import Vision

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("menu-image: \(message)\n".utf8))
    exit(2)
}

func load(_ path: String) -> CGImage {
    guard
        let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
        let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else { fail("cannot read \(path)") }
    return image
}

func find(_ path: String, _ label: String) -> Never {
    let image = load(path)
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = false
    do {
        try VNImageRequestHandler(cgImage: image).perform([request])
    } catch {
        fail("cannot read text in \(path): \(error)")
    }
    for observation in request.results ?? [] {
        guard let text = observation.topCandidates(1).first?.string, text.contains(label) else {
            continue
        }
        // Vision's box is normalised with its origin at the bottom left.
        let box = observation.boundingBox
        let column = (box.midX * CGFloat(image.width)).rounded()
        let row = ((1 - box.midY) * CGFloat(image.height)).rounded()
        print(Int(column), Int(row))
        exit(0)
    }
    exit(1)
}

func trim(_ path: String, _ out: String) -> Never {
    let image = load(path)
    let width = image.width
    let height = image.height
    guard
        let space = CGColorSpace(name: CGColorSpace.sRGB),
        let context = CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8,
            bytesPerRow: width * 4, space: space,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue,
        ),
        let data = context.data
    else { fail("cannot read the pixels of \(path)") }
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    let pixels = data.bindMemory(to: UInt8.self, capacity: width * height * 4)
    // Rows of the buffer run from the top; the shadow is under half opaque.
    var left = width, right = -1, top = height, bottom = -1
    for row in 0 ..< height {
        for column in 0 ..< width where pixels[(row * width + column) * 4 + 3] >= 128 {
            left = min(left, column)
            right = max(right, column)
            top = min(top, row)
            bottom = max(bottom, row)
        }
    }
    guard right >= 0 else { fail("\(path) has no opaque pixels") }
    let margin = 16
    let box = CGRect(
        x: max(left - margin, 0), y: max(top - margin, 0),
        width: min(right + margin, width - 1) - max(left - margin, 0) + 1,
        height: min(bottom + margin, height - 1) - max(top - margin, 0) + 1,
    )
    guard
        let cut = image.cropping(to: box),
        let destination = CGImageDestinationCreateWithURL(
            URL(fileURLWithPath: out) as CFURL, UTType.png.identifier as CFString, 1, nil,
        )
    else { fail("cannot write \(out)") }
    CGImageDestinationAddImage(destination, cut, nil)
    guard CGImageDestinationFinalize(destination) else { fail("cannot write \(out)") }
    exit(0)
}

let arguments = Array(CommandLine.arguments.dropFirst())
switch arguments.first {
case "find" where arguments.count == 3:
    find(arguments[1], arguments[2])
case "trim" where arguments.count == 3:
    trim(arguments[1], arguments[2])
default:
    fail("usage: menu-image find IMAGE LABEL | trim IMAGE OUT")
}
