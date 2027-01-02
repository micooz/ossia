import Foundation
import Testing
@testable import tauri_plugin_ossia_native

struct LibraryModelTests {
    @Test func sourceKinds() {
        for id in ["local", "website", "desktop"] {
            let source = LibrarySource(id: id, name: "", url: "", authorized: false, online: nil)
            #expect(source.isDesktop == (id == "desktop"))
        }
    }

    @Test func displayedRevisionWinsOverNewStateAndExtraFields() throws {
        let bridge = Bridge()
        let request = try bridge.library()
        let model = LibraryModel(request.state, try #require(request.actions))
        let displayed = row(savedAt: 1_800_000_000_001)
        model.state.rows = [row(savedAt: displayed.savedAt + 1)]
        model.send("open", row: displayed, fields: ["action": "delete", "id": "other",
                                                   "savedAt": 0, "page": 3])
        #expect(bridge.messages.count == 1)
        let data = Data(try #require(bridge.messages.first).utf8)
        let message = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        #expect(message["action"] as? String == "open")
        #expect(message["id"] as? String == displayed.id)
        #expect(message["savedAt"] as? Int64 == displayed.savedAt)
        #expect(message["page"] as? Int == 3)
    }

    @Test func labelsAndMissingSource() throws {
        let state = try Bridge().library().state
        #expect(state.counted("scores", 3) == "3 scores")
        #expect(state["unknown"] == "unknown")
        #expect(state.source == nil)
    }
}
