// wireframe-extract: reads documents with what macOS already has, so the
// app doesn't need poppler or tesseract installed there.
//
//   wireframe-extract text  <file.pdf>   the PDF's text layer (PDFKit)
//   wireframe-extract pages <file.pdf>   its page count
//   wireframe-extract ocr   <file>       OCR (Vision) of a PDF's pages, or of an image
//
// Text goes to stdout. Exit status 1, with a message on stderr, when the file
// can't be read. Built by src-tauri/build.rs and shipped beside the app's
// executable; called from src-tauri/src/docs.rs.

import CoreGraphics
import Foundation
import ImageIO
import PDFKit
import Vision

func fail(_ message: String) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(1)
}

func openPDF(_ url: URL) -> PDFDocument {
    guard let doc = PDFDocument(url: url) else { fail("not a readable PDF: \(url.path)") }
    if doc.isLocked && !doc.unlock(withPassword: "") { fail("the PDF is password-protected") }
    return doc
}

/// Render a page at `scale` × 72 dpi onto white, honouring its rotation and crop.
func render(_ page: PDFPage, scale: CGFloat) -> CGImage? {
    let box = page.bounds(for: .cropBox)
    let quarterTurn = page.rotation % 180 != 0
    // Keep huge pages (posters, plans) to a size Vision handles quickly.
    let longest = max(box.width, box.height) * scale
    let s = longest > 5000 ? scale * 5000 / longest : scale
    let w = Int((quarterTurn ? box.height : box.width) * s)
    let h = Int((quarterTurn ? box.width : box.height) * s)
    guard w > 0, h > 0,
          let ctx = CGContext(
              data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
              space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
    else { return nil }
    ctx.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
    ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
    ctx.scaleBy(x: s, y: s)
    page.transform(ctx, for: .cropBox)
    page.draw(with: .cropBox, to: ctx)
    return ctx.makeImage()
}

func recognize(_ image: CGImage) -> String {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = true
    if #available(macOS 13.0, *) { request.automaticallyDetectsLanguage = true }
    do {
        try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
    } catch {
        return ""
    }
    return (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
}

let args = CommandLine.arguments
guard args.count == 3 else { fail("usage: wireframe-extract text|pages|ocr <file>") }
let url = URL(fileURLWithPath: args[2])

switch args[1] {
case "text":
    let doc = openPDF(url)
    let pages = (0..<doc.pageCount).map { doc.page(at: $0)?.string ?? "" }
    print(pages.joined(separator: "\n\u{0C}\n"))

case "pages":
    print(openPDF(url).pageCount)

case "ocr":
    if url.pathExtension.lowercased() == "pdf" {
        let doc = openPDF(url)
        var out: [String] = []
        for i in 0..<doc.pageCount {
            // About 216 dpi: plenty for Vision, quick to render.
            guard let page = doc.page(at: i), let image = render(page, scale: 3) else { continue }
            out.append(recognize(image))
        }
        print(out.joined(separator: "\n\u{0C}\n"))
    } else {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { fail("not a readable image: \(url.path)") }
        print(recognize(image))
    }

default:
    fail("unknown command: \(args[1])")
}
