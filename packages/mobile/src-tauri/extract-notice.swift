import PDFKit

// Build-time helper for the plain text iOS license reader.
let url = URL(fileURLWithPath: CommandLine.arguments[1])
guard let document = PDFDocument(url: url), document.pageCount > 0 else { exit(1) }
for index in 0..<document.pageCount {
    guard let page = document.page(at: index), let text = page.string else { exit(1) }
    // PDFKit includes object placeholders and can return overprinted titles twice.
    let body = text.replacingOccurrences(of: "\u{fffc}", with: "")
        .trimmingCharacters(in: .whitespacesAndNewlines)
    guard !body.isEmpty else { exit(1) }
    print(body.replacingOccurrences(of: #"^(.{12,})\1(?=\n|$)"#, with: "$1", options: .regularExpression))
}
