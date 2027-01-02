import Foundation
import Testing
import WebKit
@testable import tauri_plugin_ossia_native

@MainActor
struct LibraryHostTests {
    @Test func cancelledAndCompletedReturn() throws {
        let bridge = Bridge()
        let request = try bridge.library()
        var initial = request.state
        initial.rows = [row()]
        let parent = UIViewController()
        let web = WKWebView(frame: parent.view.bounds)
        parent.view.addSubview(web)
        let host = LibraryHost(parent: parent, web: web, state: initial,
                               actions: try #require(request.actions))
        defer { host.detach() }
        let navigation = try #require(parent.children.first as? UINavigationController)
        let library = try #require(navigation.topViewController)
        host.update(try bridge.library(navigating: true).state)
        #expect(!library.view.isUserInteractionEnabled)
        #expect(!host.model.state.navigating)
        #expect(host.model.state.rows?.first?.id == "score")

        let reading = try bridge.library(reading: true).state
        host.update(reading)
        let reader = try #require(navigation.topViewController)
        #expect(reader !== library)
        #expect(host.model.state.rows?.first?.id == "score")

        // UIKit shows the reader again after a cancelled swipe.
        host.navigationController(navigation, didShow: reader, animated: true)
        #expect(web.superview === reader.view)
        #expect(bridge.messages.isEmpty)

        navigation.popViewController(animated: false)
        host.navigationController(navigation, didShow: library, animated: false)
        #expect(web.superview === parent.view)
        #expect(web.accessibilityElementsHidden)
        #expect(bridge.messages.count == 1)
        let data = Data(try #require(bridge.messages.first).utf8)
        #expect(try JSONDecoder().decode([String: String].self, from: data) == ["action": "back"])
        host.update(reading)
        #expect(navigation.topViewController === library)
        #expect(!library.view.isUserInteractionEnabled)
        host.update(initial)
        #expect(library.view.isUserInteractionEnabled)
    }
}
