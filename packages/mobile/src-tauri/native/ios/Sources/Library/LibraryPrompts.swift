import SwiftUI

struct LibraryPrompts: ViewModifier {
    @ObservedObject var model: LibraryModel
    let onRemove: () -> Void
    private var state: LibraryState { model.state }
    @State private var sheetVisible = false
    @State private var dismissing = false
    private var hasContent: Bool { state.pairingCode != nil || state.catalog != nil }


    func body(content: Content) -> some View {
        content
            .alert(state["confirmSource"], isPresented: .constant(state.confirmation != nil)) {
                Button(state["cancel"], role: .cancel) { model.send("dismiss") }
                Button(state.confirmLabel ?? state["continueAction"]) {
                    model.send("confirm", fields: ["name": UIDevice.current.name])
                }
            } message: {
                Text(state.confirmation ?? "")
            }
            .alert(state["removeTitle"], isPresented: .constant(state.deletion != nil)) {
                Button(state["cancel"], role: .cancel) { model.send("dismiss") }
                Button(state["removeHere"], role: .destructive) {
                    model.send("confirmRemove")
                    onRemove()
                }
            } message: {
                if let deletion = state.deletion {
                    Text(state.counted("removeCount", deletion.count) +
                        (deletion.atRisk > 0 ? "\n\n" + state.counted("atRisk", deletion.atRisk) : ""))
                }
            }
            .alert(state["failed"], isPresented: .constant(state.error != nil && !sheetVisible && !dismissing)) {
                Button(state["cancel"], role: .cancel) { model.send("cancel") }
                if state.canRetry {
                    Button(state[state.repair ? "repair" : "retry"]) { model.send("retry") }
                }
            } message: {
                Text([state.retryTitle, state.error].compactMap { $0 }.joined(separator: "\n"))
            }
            .onChange(of: hasContent || (sheetVisible && state.busy)) { show in
                // Keep the same presentation while pairing advances to the catalog.
                // Wait until dismissal completes before showing a denial or timeout.
                if !show && sheetVisible { dismissing = true }
                sheetVisible = show
            }
            .sheet(isPresented: $sheetVisible, onDismiss: { dismissing = false }) {
                Group {
                    if let code = state.pairingCode {
                        PairingView(state: state, code: code) { model.send("dismiss") }
                    } else if let catalog = state.catalog {
                        ScoreCatalogView(state: state, catalog: catalog) {
                            model.send("dismiss")
                        } submit: { ids in
                            model.send("import", fields: ["ids": ids])
                        }
                    } else {
                        ProgressView(state.activity)
                    }
                }
                .interactiveDismissDisabled()
            }
    }
}

struct DiscoveryLifecycle: ViewModifier {
    @ObservedObject var model: LibraryModel
    @ObservedObject var nearby: NearbyLibraries
    let looking: Bool

    @State private var announced = Set<String>()
    private var known: Bool { model.state.sources.contains { $0.isDesktop && $0.authorized } }

    func body(content: Content) -> some View {
        content
            .onAppear { update() }
            .onChange(of: known || looking) { _ in update() }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.didEnterBackgroundNotification)) { _ in
                nearby.stop()
            }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.willEnterForegroundNotification)) { _ in
                update()
            }
            .onChange(of: nearby.libraries) { entries in
                let urls = Set(entries.map(\.url))
                if known {
                    for url in urls.subtracting(announced) {
                        model.send("rediscover", fields: ["url": url])
                    }
                }
                announced = urls
            }
    }

    private func update() {
        if known || looking { nearby.start() }
        else { nearby.stop() }
    }
}
