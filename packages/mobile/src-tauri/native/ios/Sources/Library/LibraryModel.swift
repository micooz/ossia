import Combine
import Foundation
import Tauri

struct LibraryRequest: Decodable {
    let state: LibraryState
    let actions: Channel?
}

struct LibraryState: Decodable {
    let backEdge: CGFloat
    let canGoBack, returning, canRetry: Bool
    let reading, navigating, busy, listFailed, repair: Bool
    let activity, language: String
    let error, retryTitle, storageSize: String?
    let labels: [String: String]
    var rows: [LibraryRow]?
    let sources: [LibrarySource]
    let sourceId: String?
    let catalog: ScoreCatalog?
    let confirmation, confirmLabel, pairingCode: String?
    let deletion: Deletion?

    var source: LibrarySource? { sources.first { $0.id == sourceId } }
    subscript(_ key: String) -> String { labels[key] ?? key }

    func counted(_ key: String, _ count: Int) -> String {
        self[key].replacingOccurrences(of: "{count}", with: count.formatted())
    }
}

struct LibrarySource: Decodable, Identifiable {
    let id, name, url: String
    let authorized: Bool
    let online: Bool?

    var icon: String { isDesktop ? "desktopcomputer" : (id == "website" ? "globe" : "folder") }
    var isDesktop: Bool { id != "local" && id != "website" }
}

struct Deletion: Decodable {
    let count, atRisk: Int
}

struct ScoreCatalog: Decodable {
    struct Item: Decodable, Identifiable {
        let id, title: String
        let saved: Bool
    }
    let name: String
    let items: [Item]
}

struct LibraryRow: Decodable, Identifiable {
    let id, title, search, detail, status, offline: String
    let savedAt, importedAt, modifiedAt: Int64
    let imported, modified: String
    let sourceId, issue, markStatus: String?
    let notes: [String]
    let progress: [Int]?
}

// This model has no writable index. Actions refer to the exact displayed revision.
final class LibraryModel: ObservableObject {
    @Published var state: LibraryState
    let thumbnails = ThumbnailCache()
    private let actions: Channel

    init(_ state: LibraryState, _ actions: Channel) {
        self.state = state
        self.actions = actions
    }

    func send(_ action: String, row: LibraryRow? = nil, fields: JsonObject = [:]) {
        var message = fields
        message["action"] = action
        if let row {
            message["id"] = row.id
            message["savedAt"] = row.savedAt
        }
        actions.send(message)
    }
}
