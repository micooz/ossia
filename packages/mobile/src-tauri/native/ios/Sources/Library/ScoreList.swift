import SwiftUI

struct ScoreList: View {
    @ObservedObject var model: LibraryModel
    @AppStorage("ossia.library.grid") private var prefersGrid = false
    private var canChooseLayout: Bool { !managing && UIDevice.current.userInterfaceIdiom == .pad }
    private var grid: Bool { canChooseLayout && prefersGrid }
    @State private var query = ""
    let managing: Bool
    @State private var confirming = false
    @State private var target: LibraryRow?
    @State private var showingError = false

    private var state: LibraryState { model.state }
    private var rows: [LibraryRow] {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return (state.rows ?? []).filter { term.isEmpty || $0.search.localizedStandardContains(term) }
    }

    var body: some View {
        Group {
            if grid && !state.listFailed && !rows.isEmpty {
                ScrollView {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 175, maximum: 250), spacing: 22,
                                                alignment: .top)], spacing: 26) {
                        scoreButtons
                    }
                    .padding(.horizontal, 26)
                    .padding(.vertical, 20)
                }
                .background(Color(uiColor: .systemGroupedBackground))
            } else {
                list
            }
        }
        .scrollDismissesKeyboard(.immediately)
        .navigationTitle(managing ? state["manage"] : "")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always),
                    prompt: Text(state["searchHint"]))
        .toolbar {
            if !managing {
                if #available(iOS 26.0, *) {
                    ToolbarItem(placement: .navigationBarLeading) {
                        OssiaLogo(size: 26)
                    }.sharedBackgroundVisibility(.hidden)
                } else {
                    ToolbarItem(placement: .navigationBarLeading) {
                        OssiaLogo(size: 26)
                    }
                }
                ToolbarItemGroup(placement: .navigationBarTrailing) {
                    if canChooseLayout {
                        Button { prefersGrid.toggle() } label: {
                            Label(state[grid ? "showList" : "showGrid"],
                                  systemImage: grid ? "list.bullet" : "square.grid.2x2")
                        }
                    }
                    if state.busy {
                        ProgressView().accessibilityLabel(state.activity)
                    } else {
                        scanButton
                    }
                }
            }
        }
        .alert(state[target == nil ? "clean" : "remove"], isPresented: $confirming) {
            Button(state["cancel"], role: .cancel) {}
            Button(state[target == nil ? "clean" : "remove"], role: .destructive) {
                model.send(target == nil ? "clean" : "remove", row: target)
            }
        } message: {
            Text(target?.confirmation ?? state["cleanHint"])
        }
        .alert(state["failed"], isPresented: $showingError) {
            Button(state["cancel"], role: .cancel) { model.send("cancel") }
            if state.canRetry {
                Button(state[state.repair ? "repair" : "retry"]) { model.send("retry") }
            }
        } message: {
            Text([state.retryTitle, state.error].compactMap { $0 }.joined(separator: "\n"))
        }
        .onChange(of: state.error) { error in
            if !managing { showingError = error != nil }
        }
    }

    private var list: some View {
        List {
            if state.listFailed {
                Section {
                    Label(state["listFailed"], systemImage: "exclamationmark.circle")
                    Button(state["retry"]) { model.send("reload") }
                }
            } else if let items = state.rows {
                if managing {
                    Section {
                        Button(state["clean"]) {
                            target = nil
                            confirming = true
                        }.disabled(state.locked)
                    } footer: {
                        Text(state["storageHint"])
                    }
                }
                if managing && (state.busy || !state.notice.isEmpty) {
                    Section {
                        if state.busy {
                            HStack {
                                ProgressView()
                                Text(state.activity)
                            }
                        } else {
                            Text(state.notice)
                        }
                    }.font(.subheadline)
                }
                if items.isEmpty {
                    empty
                } else if rows.isEmpty {
                    Label(state["noMatches"], systemImage: "magnifyingglass")
                } else {
                    Section {
                        scoreButtons
                    }
                }
            } else {
                ProgressView(state["loading"])
            }
        }
        .listStyle(.insetGrouped)
    }

    private var scoreButtons: some View {
        ForEach(rows) { item in
            Button {
                if managing {
                    target = item
                    confirming = true
                } else {
                    model.send("open", row: item)
                }
            } label: {
                if grid {
                    VStack(alignment: .leading, spacing: 12) {
                        PageThumbnail(model: model, row: item)
                        details(item)
                    }.frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                } else {
                    row(item)
                }
            }
            .buttonStyle(.plain)
            .disabled(state.busy || (managing && (item.protected || state.locked)))
        }
    }

    private var scanButton: some View {
        Button { model.send("scan") } label: {
            Label(state["scan"], systemImage: "qrcode.viewfinder")
        }.disabled(state.busy)
    }

    private var empty: some View {
        VStack(spacing: 14) {
            Image(systemName: "music.note.list").font(.largeTitle).foregroundStyle(.secondary)
            Text(state["empty"]).font(.headline)
            Text(state["emptyHint"]).foregroundStyle(.secondary)
            if !managing {
                scanButton.buttonStyle(.borderedProminent)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
        .padding(.vertical, 32)
        .listRowBackground(Color.clear)
    }

    private func row(_ item: LibraryRow) -> some View {
        HStack(spacing: 12) {
            PageThumbnail(model: model, row: item).frame(width: 48)
            details(item)
            Spacer(minLength: 0)
            if managing {
                Image(systemName: item.protected ? "lock" : "trash")
                    .foregroundStyle(item.protected ? Color.secondary : Color.red)
                    .accessibilityLabel(state[item.protected ? "protected" : "remove"])
            } else {
                Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(.tertiary)
            }
        }.padding(.vertical, 5).contentShape(Rectangle())
    }

    private func details(_ item: LibraryRow) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(item.title).font(.headline).lineLimit(grid ? 2 : nil)
            Text(item.detail).font(.caption).foregroundStyle(.secondary)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) {
                    offline(item)
                    if let saved = item.saved { Text(saved).foregroundStyle(.secondary) }
                }.fixedSize(horizontal: true, vertical: false)
                VStack(alignment: .leading, spacing: 4) {
                    offline(item)
                    if let saved = item.saved { Text(saved).foregroundStyle(.secondary) }
                }
            }.font(.caption)
            ForEach(item.notes, id: \.self) { Text($0).font(.caption) }
        }
    }

    private func offline(_ item: LibraryRow) -> some View {
        HStack(spacing: 4) {
            Image(systemName: icon(item.status)).accessibilityHidden(true)
            Text(item.offline)
            if let progress = item.progress, progress.count == 2, progress[1] > 0 {
                Text("\(progress[0]) / \(progress[1])").monospacedDigit()
            }
        }
        .foregroundStyle(item.status == "damaged" ? Color.red : Color.primary)
    }

    private func icon(_ status: String) -> String {
        switch status {
        case "playable": return "checkmark.circle"
        case "damaged": return "exclamationmark.circle"
        case "preparing": return "arrow.down.circle"
        default: return "doc.text"
        }
    }
}
