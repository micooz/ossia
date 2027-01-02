import SwiftUI

struct LegalReader: View {
    let document: LegalDocument
    let zh: Bool

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                Text(zh ? "2027 年 1 月 2 日" : "January 2, 2027")
                    .font(.subheadline).foregroundStyle(.secondary)
                Text(document.introduction(zh)).lineSpacing(5).padding(.vertical, 6)
                ForEach(document.content(zh), id: \.0) { heading, body in
                    Text(heading).font(.headline).padding(.top, 12).accessibilityAddTraits(.isHeader)
                    Text(body).lineSpacing(5)
                }
            }
            .frame(maxWidth: 640, alignment: .leading)
            .textSelection(.enabled).padding(24)
        }
        .navigationTitle(document.title(zh))
        .navigationBarTitleDisplayMode(.inline)
    }
}
