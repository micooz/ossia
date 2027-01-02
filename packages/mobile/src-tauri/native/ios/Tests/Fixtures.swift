import Foundation
import Tauri
import UIKit
@testable import tauri_plugin_ossia_native

final class Bridge {
    var messages: [String] = []
    var responses: [(id: UInt64, payload: String?)] = []

    func invoke(_ command: String, _ fields: [String: Any]) throws -> Invoke {
        let data = try JSONSerialization.data(withJSONObject: fields)
        return Invoke(command: command, callback: 1, error: 2,
                      sendResponse: { self.responses.append(($0, $1)) },
                      sendChannelData: { self.messages.append($1) },
                      data: String(decoding: data, as: UTF8.self))
    }

    func library(reading: Bool = false, navigating: Bool = false) throws -> LibraryRequest {
        let state: [String: Any] = [
            "backEdge": 24, "canGoBack": reading, "returning": false, "canRetry": false,
            "reading": reading, "navigating": navigating, "busy": false, "listFailed": false,
            "repair": false, "activity": "", "language": "en", "sources": [],
            "labels": ["scores": "{count} scores"],
        ]
        return try invoke("library", ["state": state, "actions": "__CHANNEL__:7"])
            .parseArgs(LibraryRequest.self)
    }
}

func row(_ id: String = "score", savedAt: Int64 = 1) -> LibraryRow {
    LibraryRow(id: id, title: "Score", search: "", detail: "", status: "", offline: "",
               savedAt: savedAt, importedAt: 0, modifiedAt: 0, imported: "", modified: "",
               sourceId: nil, issue: nil, markStatus: nil, notes: [], progress: nil)
}

func pagePNG(width: Int = 8, height: Int = 16) -> Data {
    let size = CGSize(width: width, height: height)
    return UIGraphicsImageRenderer(size: size).pngData { context in
        context.fill(CGRect(origin: .zero, size: size))
    }
}
