import SwiftUI

struct LibrarySettings: View {
    @ObservedObject var model: LibraryModel
    private var state: LibraryState { model.state }

    var body: some View {
        Form {
            Section {
                VStack(spacing: 4) {
                    OssiaLogo(size: 46)
                    if let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String {
                        Text(state["version"] + " " + version)
                            .font(.subheadline).foregroundStyle(.secondary)
                    }
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 12)
                .listRowBackground(Color.clear)
            }
            Section {
                if let rows = state.rows, !state.listFailed {
                    LabeledContent(state["localScores"], value: rows.count.formatted())
                    LabeledContent(state["playable"], value: rows.filter { $0.status == "playable" }.count.formatted())
                }
                NavigationLink {
                    ScoreList(model: model, managing: true)
                } label: {
                    Label(state["manage"], systemImage: "internaldrive")
                }
                Button { model.send("verify") } label: {
                    HStack {
                        Label(state["verify"], systemImage: "checklist")
                        if state.checking {
                            Spacer()
                            ProgressView()
                        }
                    }
                }
            } footer: {
                if state.listFailed {
                    Text(state["listFailed"])
                } else if state.busy {
                    Text(state.activity)
                } else if !state.notice.isEmpty {
                    Text(state.notice)
                }
            }
            .disabled(state.locked || state.listFailed || state.rows == nil)
            Section {
                LabeledContent(state["license"], value: "GPL-3.0-or-later")
            }
        }
        .navigationTitle(state["settings"])
        .navigationBarTitleDisplayMode(.inline)
    }
}
