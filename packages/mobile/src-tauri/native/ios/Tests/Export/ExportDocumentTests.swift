import CoreGraphics
import Foundation
import Testing
@testable import tauri_plugin_ossia_native

struct ExportDocumentTests {
    @Test func pngNamesOrderAndLifetime() throws {
        let files: [URL]
        do {
            let document = try ExportDocument(UUID(), " ..A/B:C\nD. ", false, "")
            let page = pagePNG()
            #expect(throws: CocoaError.self) { try document.files() }
            #expect(throws: CocoaError.self) { try document.append(Data([0])) }
            try document.append(page)
            try document.append(page)
            files = try document.files()
            #expect(files.map(\.lastPathComponent) == ["A-B-C-D-001.png", "A-B-C-D-002.png"])
            try withExtendedLifetime(document) {
                for file in files {
                    let contents = try Data(contentsOf: file)
                    #expect(contents == page)
                }
            }
        }
        for file in files {
            #expect(!FileManager.default.fileExists(atPath: file.path))
        }
    }

    @Test func invalidNamesAndPasswords() throws {
        for title in [" ... ", String(repeating: "谱", count: 67)] {
            let document = try ExportDocument(UUID(), title, false, "")
            try document.append(pagePNG())
            #expect(try document.files().first?.lastPathComponent == "Ossia-001.png")
        }
        for password in ["a\nb", "谱", String(repeating: "x", count: 33)] {
            #expect(throws: CocoaError.self) { try ExportDocument(UUID(), "A", true, password) }
        }
    }

    @Test func protectedPDFPreservesPageOrientation() throws {
        let password = String(repeating: "a", count: 32)
        let document = try ExportDocument(UUID(), "Score", true, password)
        defer { withExtendedLifetime(document) {} }
        try document.append(pagePNG())
        try document.append(pagePNG(width: 16, height: 8))
        let file = try #require(document.files().first)
        let pdf = try #require(CGPDFDocument(file as CFURL))
        #expect(pdf.isEncrypted)
        #expect(!pdf.isUnlocked)
        #expect(pdf.unlockWithPassword(password))
        #expect(pdf.numberOfPages == 2)
        #expect(pdf.page(at: 1)?.getBoxRect(.mediaBox).size == CGSize(width: 421, height: 842))
        #expect(pdf.page(at: 2)?.getBoxRect(.mediaBox).size == CGSize(width: 842, height: 421))
    }
}
