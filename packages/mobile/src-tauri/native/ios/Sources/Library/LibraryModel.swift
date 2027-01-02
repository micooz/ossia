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
    let reading, busy, locked, listFailed, checking, repair: Bool
    let notice, activity: String
    let error, retryTitle: String?
    let labels: [String: String]
    var rows: [LibraryRow]?

    subscript(_ key: String) -> String { labels[key] ?? key }
}

struct LibraryRow: Decodable, Identifiable {
    let id, title, search, detail, confirmation, status, offline: String
    let savedAt: Int64
    let protected: Bool
    let saved: String?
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

    func send(_ action: String, row: LibraryRow? = nil) {
        var message: JsonObject = ["action": action]
        if let row {
            message["id"] = row.id
            message["savedAt"] = row.savedAt
        }
        actions.send(message)
    }
}
