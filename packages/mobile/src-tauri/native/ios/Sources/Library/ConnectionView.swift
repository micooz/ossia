import SwiftUI

enum ConnectionChoice {
    case nearby(String)
    case scan
    case scanLibrary
    case address
}

struct ConnectionView: View {
    @ObservedObject var model: LibraryModel
    @ObservedObject var nearby: NearbyLibraries
    let choose: (ConnectionChoice) -> Void
    @State private var address = ""
    @FocusState private var editing: Bool
    private var url: String { address.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var state: LibraryState { model.state }

    var body: some View {
        GeometryReader { bounds in
            ScrollView {
                VStack(spacing: 28) {
                    VStack(spacing: 18) {
                        OssiaLogo(size: 42).fixedSize()
                        connectionHeader
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        Text(state["nearby"]).font(.subheadline.weight(.medium))
                            .foregroundStyle(.secondary).padding(.leading, 14)
                        VStack(spacing: 0) {
                            if nearby.blocked {
                                Text(state["networkDenied"]).font(.subheadline)
                                    .padding(.horizontal, 16).padding(.top, 14)
                                Button(state["openSettings"]) {
                                    if let url = URL(string: UIApplication.openSettingsURLString) {
                                        UIApplication.shared.open(url)
                                    }
                                }.padding(12)
                            } else if nearby.libraries.isEmpty {
                                HStack {
                                    if nearby.searching { ProgressView().controlSize(.small) }
                                    Text(state[nearby.searching ? "discovering" : "notFoundNearby"])
                                        .foregroundStyle(.secondary)
                                    Spacer()
                                    if !nearby.searching {
                                        Button {
                                            nearby.stop()
                                            nearby.start()
                                        } label: {
                                            Label(state["retry"], systemImage: "arrow.clockwise")
                                                .labelStyle(.iconOnly).frame(width: 44, height: 44)
                                        }
                                    }
                                }
                                .padding(.leading, 16).padding(.trailing, 6).frame(minHeight: 56)
                            } else {
                                ForEach(nearby.libraries) { library in
                                    if library.id != nearby.libraries.first?.id {
                                        Divider().padding(.leading, 52)
                                    }
                                    Button { choose(.nearby(library.url)) } label: {
                                        HStack(spacing: 12) {
                                            Image(systemName: "desktopcomputer").frame(width: 24)
                                            VStack(alignment: .leading, spacing: 3) {
                                                Text(library.name).font(.headline)
                                                Text(library.url).foregroundStyle(.secondary).font(.caption)
                                            }
                                            Spacer()
                                            Image(systemName: "chevron.right").foregroundStyle(.tertiary)
                                        }.padding(16).contentShape(Rectangle())
                                    }.buttonStyle(.plain)
                                }
                            }
                        }
                        .frame(maxWidth: .infinity)
                        .background(Color(uiColor: .secondarySystemGroupedBackground),
                                    in: RoundedRectangle(cornerRadius: 16))
                    }
                    VStack(spacing: 8) {
                        Button { choose(.scanLibrary) } label: {
                            Label(state["scanLibrary"], systemImage: "qrcode.viewfinder")
                                .font(.headline).frame(maxWidth: .infinity, minHeight: 32)
                        }.buttonStyle(.borderedProminent).buttonBorderShape(.capsule)
                        NavigationLink {
                            addressEntry
                        } label: {
                            Label(state["enterAddress"], systemImage: "link").frame(minHeight: 44)
                        }
                    }
                }
                .disabled(state.busy)
                .frame(maxWidth: 440)
                .padding(24)
                .frame(maxWidth: .infinity, minHeight: bounds.size.height, alignment: .center)
            }
        }
        .background(Color(uiColor: .systemGroupedBackground))
        .onAppear { nearby.start() }
    }

    private var connectionHeader: some View {
        VStack(spacing: 12) {
            Text(state["connectLibrary"]).font(.title2.bold())
                .fixedSize(horizontal: false, vertical: true)
            Text(state["connectHelp"]).foregroundStyle(.secondary)
                .font(.subheadline).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private var addressField: some View {
        HStack(spacing: 12) {
            Image(systemName: "link").foregroundStyle(.secondary)
            TextField(state["libraryAddress"], text: $address)
                .keyboardType(.URL).textInputAutocapitalization(.never)
                .autocorrectionDisabled().textFieldStyle(.plain)
                .focused($editing).submitLabel(.go)
                .onSubmit { if !url.isEmpty && !state.busy { choose(.nearby(url)) } }
            if !address.isEmpty {
                Button {
                    address = ""
                    editing = true
                } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary)
                        .frame(width: 44, height: 44)
                }.accessibilityLabel(state["clearAddress"])
            }
        }
        .padding(.leading, 16).padding(.trailing, address.isEmpty ? 16 : 4)
        .frame(minHeight: 56)
        .background(Color(uiColor: .secondarySystemGroupedBackground),
                    in: RoundedRectangle(cornerRadius: 16))
        .contentShape(Rectangle()).onTapGesture { editing = true }
    }

    private var addressEntry: some View {
        VStack(spacing: 12) {
            GeometryReader { bounds in
                let compact = bounds.size.height < 270
                ScrollView {
                    VStack(spacing: compact ? 10 : 24) {
                        connectionHeader
                        addressField
                    }
                    .frame(maxWidth: .infinity, minHeight: bounds.size.height)
                }
                .scrollDismissesKeyboard(.interactively)
            }
            Button { choose(.nearby(url)) } label: {
                Text(state["connectAction"]).font(.headline)
                    .frame(maxWidth: .infinity, minHeight: 36)
            }
            .buttonStyle(.borderedProminent).buttonBorderShape(.capsule)
            .disabled(url.isEmpty || state.busy)
        }
        .frame(maxWidth: 440).padding(.horizontal, 20).padding(.bottom, 16)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(uiColor: .systemGroupedBackground))
        .navigationTitle(state["enterAddress"]).navigationBarTitleDisplayMode(.inline)
        .toolbar(.visible, for: .navigationBar)
        .onAppear { editing = true }
    }
}

struct PairingView: View {
    let state: LibraryState
    let code: String
    let cancel: () -> Void

    var body: some View {
        VStack(spacing: 18) {
            Image(systemName: "desktopcomputer").font(.largeTitle)
            Text(state["pairingTitle"]).font(.title2.bold())
            Text(state["pairingHint"]).foregroundStyle(.secondary)
            Text(code).font(.largeTitle.bold().monospacedDigit()).tracking(5)
                .lineLimit(1).minimumScaleFactor(0.65)
                .accessibilityLabel(code.map(String.init).joined(separator: " "))
            HStack {
                ProgressView()
                Text(state["waitingApproval"]).font(.subheadline).foregroundStyle(.secondary)
            }
            Button(state["cancel"], role: .cancel, action: cancel).frame(minHeight: 44)
        }.multilineTextAlignment(.center).padding(24)
    }
}

struct ScoreCatalogView: View {
    let state: LibraryState
    let catalog: ScoreCatalog
    let cancel: () -> Void
    let submit: ([String]) -> Void
    @State private var query = ""
    @State private var selected = Set<String>()

    private var matches: [ScoreCatalog.Item] {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return catalog.items.filter { term.isEmpty || $0.title.localizedStandardContains(term) }
    }

    var body: some View {
        let items = matches
        let eligible = Set(items.filter { !$0.saved }.map(\.id))
        let all = eligible.isSubset(of: selected)
        let targets = catalog.items.filter { !$0.saved && selected.contains($0.id) }.map(\.id)
        NavigationStack {
            VStack(spacing: 0) {
                if items.isEmpty {
                    EmptyScores(state: state, title: catalog.items.isEmpty ? "noRemote" : "noMatches")
                } else {
                    List(items) { item in
                        Button {
                            if !selected.insert(item.id).inserted { selected.remove(item.id) }
                        } label: {
                            HStack(spacing: 12) {
                                SelectionCircle(selected: selected.contains(item.id) || item.saved)
                                Text(item.title).multilineTextAlignment(.leading)
                                Spacer()
                                if item.saved {
                                    Text(state["savedHere"]).font(.caption).foregroundStyle(.secondary)
                                }
                            }.contentShape(Rectangle()).frame(minHeight: 32)
                        }
                        .buttonStyle(.plain).disabled(item.saved)
                        .accessibilityAddTraits(selected.contains(item.id) ? .isSelected : [])
                    }
                    .scrollDismissesKeyboard(.immediately)
                }
                HStack {
                    Button(state[all && !eligible.isEmpty ? "deselectScores" : "selectAllScores"]) {
                        if all { selected.subtract(eligible) }
                        else { selected.formUnion(eligible) }
                    }.disabled(eligible.isEmpty)
                    Spacer()
                    Text(state.counted("selectedCount", targets.count))
                        .font(.subheadline).foregroundStyle(.secondary)
                }.padding().background(.bar)
            }
            .navigationTitle(catalog.name)
            .navigationBarTitleDisplayMode(.inline)
            .background(Color(uiColor: .systemGroupedBackground))
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always),
                        prompt: Text(state["searchHint"]))
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(state["cancel"], action: cancel)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(state["importAction"]) { submit(targets) }
                        .disabled(targets.isEmpty || state.busy)
                }
            }
        }
    }
}
