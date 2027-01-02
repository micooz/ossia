import SwiftUI

struct LibrarySettings: View {
    @ObservedObject var model: LibraryModel
    @Environment(\.openURL) private var openURL
    private var state: LibraryState { model.state }
    private var zh: Bool { state.language == "zh-CN" }
    private let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String

    var body: some View {
        Form {
            Section(zh ? "外观" : "Appearance") {
                Button {
                    if let url = URL(string: UIApplication.openSettingsURLString) { openURL(url) }
                } label: {
                    LabeledContent(zh ? "语言" : "Language") {
                        HStack(spacing: 6) {
                            Text(zh ? "简体中文" : "English")
                            Image(systemName: "arrow.up.right").font(.footnote).accessibilityHidden(true)
                        }.fixedSize()
                    }
                }.tint(.primary)
                LabeledContent(zh ? "颜色主题" : "Color theme", value: zh ? "跟随系统" : "System")
            }
            Section(zh ? "存储" : "Storage") {
                LabeledContent(state["localScores"]) {
                    if !state.listFailed, let rows = state.rows {
                        Text(zh ? "\(rows.count) 份" : rows.count.formatted())
                    } else { Text("—") }
                }
                LabeledContent(zh ? "占用空间" : "Space used", value: state.storageSize ?? "—")
            }
            Section(zh ? "隐私与法律" : "Privacy & Legal") {
                ForEach(LegalDocument.allCases, id: \.self) { document in
                    NavigationLink(document.title(zh)) {
                        LegalReader(document: document, zh: zh).toolbar(.hidden, for: .tabBar)
                    }
                }
                NavigationLink(zh ? "开源软件许可" : "Open source licenses") {
                    Licenses(zh: zh).toolbar(.hidden, for: .tabBar)
                }
            }
            Section {
                LabeledContent(state["version"], value: version ?? "—")
                external(zh ? "官方网站" : "Official website", "https://ossia.apporz.com/")
                external(zh ? "反馈问题" : "Report an issue", "https://github.com/micooz/ossia/issues")
            } header: {
                Text(zh ? "关于" : "About")
            } footer: {
                let year = Calendar(identifier: .gregorian).component(.year, from: Date())
                Text(verbatim: "© \(year) Ossia")
                    .frame(maxWidth: .infinity).padding(.vertical, 22)
            }
        }
        .navigationTitle(state["settings"])
        .toolbar { ToolbarItem(placement: .principal) { OssiaLogo(size: 25) } }
        .navigationBarTitleDisplayMode(.inline)
    }

    private func external(_ title: String, _ address: String) -> some View {
        Link(destination: URL(string: address)!) {
            HStack {
                Text(title).foregroundStyle(.primary)
                Spacer()
                Image(systemName: "arrow.up.right").font(.footnote).foregroundStyle(.secondary)
            }
        }.tint(.primary)
    }
}

private struct Licenses: View {
    let zh: Bool
    @State private var notices: NoticeCatalog?
    @State private var failed = false

    var body: some View {
        Group {
            if failed {
                Text(zh ? "无法读取许可文件" : "Could not load the license notices.")
            } else if let notices {
                NoticeList(texts: notices.software, audio: notices.audio, zh: zh)
            } else {
                ProgressView()
            }
        }
        .navigationTitle(zh ? "开源软件许可" : "Open source licenses")
        .navigationBarTitleDisplayMode(.inline)
        .task {
            do {
                notices = try await Task.detached {
                    guard let file = Bundle.main.url(forResource: "Notices", withExtension: "json")
                    else { throw CocoaError(.fileNoSuchFile) }
                    return try JSONDecoder().decode(NoticeCatalog.self, from: Data(contentsOf: file))
                }.value
            } catch { failed = true }
        }
    }
}

private struct NoticeList: View {
    let texts: [String: String]
    let audio: [String: String]
    let zh: Bool
    @State private var query = ""

    var body: some View {
        let names = NoticeCatalog.matches(texts, query: query)
        let sounds = NoticeCatalog.matches(audio, query: query)
        List {
            if names.isEmpty && sounds.isEmpty {
                Text(zh ? "未找到匹配的许可" : "No matching licenses").foregroundStyle(.secondary)
            }
            ForEach(names, id: \.self) { name in
                NoticeLink(name: name, text: texts[name] ?? "")
            }
            if !query.isEmpty {
                ForEach(sounds, id: \.self) { name in
                    NoticeLink(name: name, text: audio[name] ?? "")
                }
            } else if !audio.isEmpty {
                Section {
                    let label = zh ? "按需下载的音源许可" : "Licenses for downloadable sounds"
                    NavigationLink(label) {
                        List {
                            ForEach(sounds, id: \.self) { name in
                                NoticeLink(name: name, text: audio[name] ?? "")
                            }
                        }.navigationTitle(label).navigationBarTitleDisplayMode(.inline).toolbar(.hidden, for: .tabBar)
                    }
                }
            }
        }
        .searchable(text: $query)
    }
}

private struct NoticeLink: View {
    let name: String
    let text: String

    var body: some View {
        NavigationLink(name) {
            ScrollView {
                Text(verbatim: text).font(.callout)
                    .textSelection(.enabled).frame(maxWidth: 650, alignment: .leading).padding(20)
            }.navigationTitle(name).navigationBarTitleDisplayMode(.inline).toolbar(.hidden, for: .tabBar)
        }
    }
}
