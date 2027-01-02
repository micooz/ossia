import CoreGraphics
import Foundation
import ImageIO

/// Own the temporary files until the system finishes sharing this export.
final class ExportDocument {
    let id: UUID
    private let directory: URL
    private let name: String
    private let pdf: Bool
    private let password: String
    private var pages: [URL] = []

    init(_ id: UUID, _ title: String, _ pdf: Bool, _ password: String) throws {
        guard password.utf8.count <= 32, password.utf8.allSatisfy({ (32...126).contains($0) }) else {
            throw CocoaError(.fileWriteInvalidFileName)
        }
        self.id = id
        self.pdf = pdf
        self.password = password
        // Never interpret a score title or a caller-supplied identifier as a path.
        let safe = title.components(separatedBy: .controlCharacters.union(
            CharacterSet(charactersIn: "/\\:"))).joined(separator: "-")
            .trimmingCharacters(in: .whitespaces.union(CharacterSet(charactersIn: ".")))
        name = safe.isEmpty || safe.utf8.count > 200 ? "Ossia" : safe
        directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    }

    deinit { try? FileManager.default.removeItem(at: directory) }

    func append(_ data: Data) throws {
        guard data.starts(with: [137, 80, 78, 71, 13, 10, 26, 10]) else {
            throw CocoaError(.fileReadCorruptFile)
        }
        let file = directory.appendingPathComponent(String(format: "%@-%03d.png", name, pages.count + 1))
        try data.write(to: file)
        pages.append(file)
    }

    func files() throws -> [URL] {
        guard !pages.isEmpty else { throw CocoaError(.fileReadCorruptFile) }
        guard pdf else { return pages }
        let output = directory.appendingPathComponent(name + ".pdf")
        let options: [CFString: Any] = password.isEmpty ? [:] : [
            kCGPDFContextUserPassword: password,
            kCGPDFContextOwnerPassword: password,
            kCGPDFContextEncryptionKeyLength: 128
        ]
        guard let context = CGContext(output as CFURL, mediaBox: nil, options as CFDictionary) else {
            throw CocoaError(.fileWriteUnknown)
        }
        for page in pages {
            try autoreleasepool {
                guard let source = CGImageSourceCreateWithURL(page as CFURL, nil),
                      let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
                    throw CocoaError(.fileReadCorruptFile)
                }
                // Use the long edge of A4, preserving each sheet's aspect and orientation.
                let scale = 842 / CGFloat(max(image.width, image.height))
                var bounds = CGRect(x: 0, y: 0, width: CGFloat(image.width) * scale,
                                    height: CGFloat(image.height) * scale)
                let mediaBox = Data(bytes: &bounds, count: MemoryLayout<CGRect>.size)
                context.beginPDFPage([kCGPDFContextMediaBox: mediaBox] as CFDictionary)
                context.draw(image, in: bounds)
                context.endPDFPage()
            }
        }
        context.closePDF()
        // Never present an unprotected or unreadable file when a password was requested.
        guard let document = CGPDFDocument(output as CFURL),
              password.isEmpty || (document.isEncrypted && !document.isUnlocked
                  && document.unlockWithPassword(password)),
              document.numberOfPages == pages.count else {
            throw CocoaError(.fileWriteUnknown)
        }
        return [output]
    }
}
