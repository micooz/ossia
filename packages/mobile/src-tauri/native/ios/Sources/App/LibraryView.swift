import SwiftUI

struct LibraryView: View {
    @ObservedObject var model: LibraryModel
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        TabView {
            NavigationStack {
                ScoreList(model: model)
            }
            .environment(\.horizontalSizeClass, width)
            .tabItem { Label(model.state["scores"], systemImage: "music.note.list") }

            NavigationStack {
                LibrarySettings(model: model)
            }
            .environment(\.horizontalSizeClass, width)
            .tabItem { Label(model.state["settings"], systemImage: "gearshape") }
        }
        // UIKit only owns the reader transition. Each tab supplies its own navigation bar.
        .toolbar(.hidden, for: .navigationBar)
        // Keep the tabs at the bottom on iPad, without narrowing either page.
        .environment(\.horizontalSizeClass, .compact)
        .environment(\.locale, Locale(identifier: model.state.language))
    }
}

struct OssiaLogo: View {
    private static let mark = UIImage(contentsOfFile:
        Bundle.main.bundleURL.appendingPathComponent("OssiaMark.png").path
    )
    let size: CGFloat

    var body: some View {
        HStack(spacing: size / 4) {
            if let mark = Self.mark {
                Image(uiImage: mark).renderingMode(.original)
                    .resizable().frame(width: size, height: size)
                    .clipShape(RoundedRectangle(cornerRadius: size * 0.23, style: .continuous))
            }
            Image("OssiaWordmark", bundle: .main)
                .renderingMode(.template).resizable().scaledToFit()
                .frame(width: size * 2.45, height: size * 1.6).foregroundStyle(.primary)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Ossia")
    }
}
