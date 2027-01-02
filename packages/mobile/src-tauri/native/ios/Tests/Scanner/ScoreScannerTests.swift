import Foundation
import Testing
@testable import tauri_plugin_ossia_native

struct ScoreScannerTests {
    @Test(arguments: ["success", "cancel", "failure"])
    func onlyFirstEventCompletesAfterDismissal(_ event: String) throws {
        let bridge = Bridge()
        let request = ScanRequest(try bridge.invoke("scan", [:]))
        let content = event == "success" ? "ossia" : nil
        let error = event == "failure" ? "camera" : nil
        let complete = try #require(request.takeCompletion(content: content, error: error))
        #expect(request.takeCompletion(content: "late") == nil)
        #expect(request.takeCompletion(error: "camera") == nil)
        #expect(bridge.responses.isEmpty)
        complete()
        #expect(bridge.responses.count == 1)
        let response = try #require(bridge.responses.first)
        #expect(response.id == (error == nil ? 1 : 2))
        let data = Data(try #require(response.payload).utf8)
        let payload = try JSONDecoder().decode([String: String].self, from: data)
        #expect(payload["content"] == content)
        #expect(payload["message"] == error)
    }
}
