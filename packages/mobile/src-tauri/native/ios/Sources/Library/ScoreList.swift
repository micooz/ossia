import SwiftUI

struct ScoreList: View {
    @ObservedObject var model: LibraryModel
    @StateObject private var nearby = NearbyLibraries()
    @AppStorage("ossia.library.grid") private var prefersGrid = false
    @AppStorage("ossia.library.modified") private var byModification = false
    @AppStorage("ossia.library.descending") private var newestFirst = true
    @State private var query = ""
    @State private var selecting = false
    @State private var selected = Set<String>()
    @State private var connecting = false
    @State private var choice: ConnectionChoice?
    @State private var enteringAddress = false
    @State private var address = ""
    @FocusState private var searching: Bool
    @Environment(\.horizontalSizeClass) private var width
    private var wide: Bool { width == .regular && canChooseLayout }

    private var state: LibraryState { model.state }
    private var canChooseLayout: Bool { UIDevice.current.userInterfaceIdiom == .pad }
    private var grid: Bool { canChooseLayout && prefersGrid }
    private var inset: CGFloat { canChooseLayout ? 26 : 16 }
    private var firstConnection: Bool {
        state.sources.isEmpty && state.rows?.isEmpty == true && !state.listFailed
    }

    private var visibleRows: [LibraryRow] {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return (state.rows ?? []).filter {
            $0.sourceId == state.sourceId && (term.isEmpty || $0.search.localizedStandardContains(term))
        }.sorted { a, b in
            let left = byModification ? a.modifiedAt : a.importedAt
            let right = byModification ? b.modifiedAt : b.importedAt
            if left == right { return a.id < b.id }
            return newestFirst ? left > right : left < right
        }
    }

    var body: some View {
        Group {
            if state.listFailed {
                VStack(spacing: 16) {
                    Label(state["listFailed"], systemImage: "exclamationmark.circle")
                    Button(state["retry"]) { model.send("reload") }
                }
            } else if state.rows == nil {
                ProgressView(state["loading"])
            } else if firstConnection {
                ConnectionView(model: model, nearby: nearby, choose: connect)
                    .toolbar(.hidden, for: .navigationBar)
            } else {
                library(visibleRows)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(uiColor: .systemGroupedBackground))
        .overlay(alignment: .top) {
            if !state.activity.isEmpty && !state.reading && state.pairingCode == nil {
                HStack {
                    ProgressView().controlSize(.small)
                    Text(state.activity).font(.subheadline)
                }
                .padding(.horizontal, 16).padding(.vertical, 10)
                .background(.regularMaterial, in: Capsule()).padding(.top, 6)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if selecting {
                selectionToolbar
            } else if !firstConnection && !state.listFailed && state.rows != nil {
                if #available(iOS 26, *) {
                    ToolbarItem(placement: .navigationBarLeading) {
                        OssiaLogo(size: 25).fixedSize().offset(x: wide ? 16 : 0)
                    }.sharedBackgroundVisibility(.hidden)
                } else {
                    ToolbarItem(placement: .navigationBarLeading) { OssiaLogo(size: 25).fixedSize() }
                }
                if wide {
                    ToolbarItem(placement: .principal) { sourceMenu.disabled(state.busy) }
                }
                if let source = state.source, source.isDesktop && !source.authorized,
                   state.rows?.contains(where: { $0.sourceId == source.id }) == true {
                    ToolbarItem(placement: .navigationBarTrailing) {
                        Button { connect(.nearby(source.url)) } label: {
                            Label(state["reauthorize"], systemImage: "lock").labelStyle(.iconOnly)
                        }.disabled(state.busy)
                    }
                    if #available(iOS 26, *) {
                        ToolbarSpacer(.fixed, placement: .topBarTrailing)
                    }
                }
                ToolbarItem(placement: .navigationBarTrailing) {
                    Button(state["selectScores"]) { selecting = true }
                        .disabled(state.busy || !(state.rows ?? []).contains { $0.sourceId == state.sourceId })
                }
                if #available(iOS 26, *) {
                    ToolbarSpacer(.fixed, placement: .topBarTrailing)
                }
                ToolbarItemGroup(placement: .navigationBarTrailing) {
                    if canChooseLayout {
                        Button { prefersGrid.toggle() } label: {
                            Label(state[grid ? "showList" : "showGrid"],
                                  systemImage: grid ? "list.bullet" : "square.grid.2x2")
                        }.disabled(state.busy)
                    }
                    sortMenu.disabled(state.busy)
                    addMenu.disabled(state.busy)
                }
            }
        }
        .onChange(of: state.sourceId) { _ in
            query = ""
            stopSelection()
        }
        .onChange(of: state.rows?.map(\.id)) { ids in
            if let ids { selected.formIntersection(ids) }
        }
        .sheet(isPresented: $connecting, onDismiss: {
            if let choice { connect(choice) }
            choice = nil
        }) {
            NavigationStack {
                ConnectionView(model: model, nearby: nearby) {
                    choice = $0
                    connecting = false
                }
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(state["cancel"]) { connecting = false }
                    }
                }
            }
        }
        .alert(state["scoreAddress"], isPresented: $enteringAddress) {
            TextField(state["addressHint"], text: $address)
                .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
            Button(state["cancel"], role: .cancel) {}
            Button(state["importAction"]) {
                model.send("scoreLink", fields: ["url": address.trimmingCharacters(in: .whitespacesAndNewlines)])
            }.disabled(address.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        }
        .modifier(LibraryPrompts(model: model, onRemove: stopSelection))
        .modifier(DiscoveryLifecycle(model: model, nearby: nearby, looking: connecting || firstConnection))
    }

    private func connect(_ choice: ConnectionChoice) {
        searching = false
        switch choice {
        case .nearby(let url): model.send("connect", fields: ["url": url, "name": UIDevice.current.name])
        case .scanLibrary: model.send("scanLibrary", fields: ["name": UIDevice.current.name])
        case .scan: model.send("scan")
        case .address:
            address = ""
            enteringAddress = true
        }
    }

    private func library(_ rows: [LibraryRow]) -> some View {
        VStack(spacing: 0) {
            VStack(spacing: 8) {
                if !wide && !selecting {
                    sourceMenu.disabled(state.busy).frame(maxWidth: .infinity, alignment: .leading)
                }
                HStack {
                    searchField
                    if searching {
                        Button(state["cancel"]) {
                            query = ""
                            searching = false
                        }.fixedSize()
                    }
                }
            }
            .padding(.horizontal, inset)
            .padding(.top, 4).padding(.bottom, 12)
            GeometryReader { bounds in
                ScrollView {
                    Group {
                        if rows.isEmpty {
                            let filtered = !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            VStack {
                                EmptyScores(state: state, title: filtered ? "noMatches" : "noImported")
                                    .fixedSize(horizontal: false, vertical: true)
                                if !filtered {
                                    if let source = state.source, source.isDesktop {
                                        browse(source, empty: true)
                                    } else {
                                        Button(state["connectLibrary"]) { connecting = true }
                                    }
                                }
                            }
                            .frame(minHeight: max(0, bounds.size.height - 32))
                        } else if grid {
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 175, maximum: 250),
                                                         spacing: 22, alignment: .top)], spacing: 24) {
                                tiles(rows)
                            }
                        } else {
                            LazyVStack(spacing: 0) { tiles(rows) }
                                .padding(.horizontal, 14)
                                .background(Color(uiColor: .secondarySystemGroupedBackground),
                                            in: RoundedRectangle(cornerRadius: 16))
                        }
                    }
                    .padding(.horizontal, inset).padding(.vertical, 8)
                    .padding(.bottom, 22)
                }
                .id(state.sourceId)
                .scrollDismissesKeyboard(.immediately)
                .refreshable {
                    if !selecting && !state.busy { model.send("refresh") }
                }
            }
        }
    }

    private func tiles(_ rows: [LibraryRow]) -> some View {
        ForEach(rows) { item in
            ScoreTile(model: model, item: item, time: byModification ? item.modified : item.imported,
                      grid: grid, selecting: selecting, selected: selected.contains(item.id)) {
                searching = false
                if selecting {
                    if !selected.insert(item.id).inserted { selected.remove(item.id) }
                } else {
                    model.send("open", row: item)
                }
            }
            .id("\(item.id):\(item.savedAt)")
            .disabled(state.busy)
            if !grid && item.id != rows.last?.id { Divider().padding(.leading, 58) }
        }
    }

    private var searchField: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
            TextField(state["searchHint"], text: $query)
                .autocorrectionDisabled().submitLabel(.search).focused($searching)
                .onSubmit { searching = false }
            if !query.isEmpty {
                Button {
                    query = ""
                } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary)
                }.accessibilityLabel(state["clearQuery"])
            }
        }
        .frame(minHeight: 42).padding(.horizontal, 14)
        .background(Color(uiColor: .secondarySystemGroupedBackground), in: Capsule())
    }

    private var orderedSources: [LibrarySource] {
        state.sources.sorted { left, right in
            if left.id == "local" || right.id == "local" { return right.id != "local" }
            if left.authorized != right.authorized { return left.authorized }
            return left.name.localizedStandardCompare(right.name) == .orderedAscending
        }
    }

    private var sourceMenu: some View {
        Menu {
            ForEach(orderedSources) { source in
                Button {
                    model.send("switch", fields: ["id": source.id])
                } label: {
                    Label(source.name, systemImage: source.id == state.sourceId ? "checkmark" : source.icon)
                    if source.isDesktop {
                        if !source.authorized { Text(state["needsAuth"]) }
                        else if source.online == false { Text(state["sourceOffline"]) }
                    }
                }
            }
            Divider()
            Button { connecting = true } label: {
                Label(state["connectLibrary"], systemImage: "plus")
            }
        } label: {
            HStack(spacing: 8) {
                if let source = state.source {
                    Image(systemName: source.icon).font(.subheadline)
                    Text(source.name).font(.subheadline.weight(.medium)).lineLimit(1)
                    if source.authorized && source.online == false {
                        Image(systemName: "wifi.slash").font(.caption)
                    }
                }
                Image(systemName: "chevron.down").font(.caption.bold()).foregroundStyle(.secondary)
            }
            .foregroundStyle(.primary).frame(minHeight: 44).contentShape(Rectangle())
        }
        .tint(.primary)
        .accessibilityLabel(state["switchLibrary"])
        .accessibilityValue(state.source?.name ?? "")
    }

    private var sortMenu: some View {
        Menu {
            sortOption(modified: false)
            sortOption(modified: true)
        } label: {
            Label(state["libraryOptions"], systemImage: "arrow.up.arrow.down")
        }
        .accessibilityValue(state[byModification ? "modifiedAt" : "importedAt"] + ", " +
                            state[newestFirst ? "newestFirst" : "oldestFirst"])
    }

    private func sortOption(modified: Bool) -> some View {
        let title = state[modified ? "modifiedAt" : "importedAt"]
        return Toggle(isOn: Binding(get: { byModification == modified }, set: { _ in
            if byModification == modified { newestFirst.toggle() }
            else { byModification = modified }
        })) {
            Text(title)
            if byModification == modified {
                Text(state[newestFirst ? "newestFirst" : "oldestFirst"])
            }
        }
    }

    private var addMenu: some View {
        Menu {
            if let source = state.source, source.isDesktop && source.authorized { browse(source) }
            Button { connect(.scan) } label: { Label(state["scan"], systemImage: "qrcode.viewfinder") }
            Button { connect(.address) } label: { Label(state["scoreAddress"], systemImage: "link") }
            Divider()
            Button { connecting = true } label: {
                Label(state["connectLibrary"], systemImage: "desktopcomputer")
            }
        } label: {
            Label(state["newScore"], systemImage: "plus")
        }.accessibilityLabel(state["newScore"])
    }

    private func browse(_ source: LibrarySource, empty: Bool = false) -> some View {
        Button {
            if source.authorized { model.send("browse", fields: ["id": source.id]) }
            else { connect(.nearby(source.url)) }
        } label: {
            Label(state[source.authorized ? (empty ? "importComputer" : "browseCatalog") : "needsAuth"],
                  systemImage: source.authorized ? "square.and.arrow.down" : "lock")
        }.disabled(state.busy)
    }

    @ToolbarContentBuilder private var selectionToolbar: some ToolbarContent {
        let eligible = Set(visibleRows.map(\.id))
        let all = !eligible.isEmpty && eligible.isSubset(of: selected)
        ToolbarItem(placement: .navigationBarLeading) {
            Button(state[all ? "deselectScores" : "selectAllScores"]) {
                if all { selected.subtract(eligible) }
                else { selected.formUnion(eligible) }
            }.disabled(state.busy || eligible.isEmpty)
        }
        ToolbarItem(placement: .principal) {
            Text(state.counted("selectedCount", selected.count)).font(.subheadline)
        }
        ToolbarItem(placement: .navigationBarTrailing) {
            Button(role: .destructive) {
                let targets = (state.rows ?? []).filter {
                    $0.sourceId == state.sourceId && selected.contains($0.id)
                }.map { ["id": $0.id, "savedAt": $0.savedAt] as [String: Any] }
                model.send("removeMany", fields: ["targets": targets])
            } label: {
                Label(state["removeHere"], systemImage: "trash")
                    .labelStyle(.iconOnly)
            }.disabled(state.busy || selected.isEmpty)
        }
        if #available(iOS 26, *) {
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
        }
        ToolbarItem(placement: .navigationBarTrailing) {
            Button(state["cancel"], action: stopSelection).disabled(state.busy)
        }
    }

    private func stopSelection() {
        selected.removeAll()
        selecting = false
    }
}
