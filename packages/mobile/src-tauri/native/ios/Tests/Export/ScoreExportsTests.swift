import Foundation
import Testing
@testable import tauri_plugin_ossia_native

struct ScoreExportsTests {
    @Test func replacedAndCancelledSessionsRejectStalePages() throws {
        let exports = ScoreExports()
        let first = UUID().uuidString
        let second = UUID().uuidString
        func send(_ action: String, _ id: String, error: String? = nil) throws {
            let bridge = Bridge()
            var fields = ["action": action, "id": id] as [String: Any]
            if action == "start" {
                fields["title"] = "Test"
                fields["pdf"] = false
            }
            try exports.handle(bridge.invoke("share", fields))
            #expect(bridge.responses.count == 1)
            let response = try #require(bridge.responses.first)
            if let error {
                #expect(response.id == 2)
                let data = Data(try #require(response.payload).utf8)
                #expect(try JSONDecoder().decode([String: String].self, from: data)["message"] == error)
            } else {
                #expect(response.id == 1)
            }
        }
        try send("start", first)
        try send("start", second)
        try send("page", first, error: "unknownExport")
        try send("page", second, error: "missingPage")
        try send("cancel", second)
        try send("page", second, error: "unknownExport")
    }
}
