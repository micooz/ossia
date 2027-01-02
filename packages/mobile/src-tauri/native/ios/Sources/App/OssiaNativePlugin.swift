import Tauri
import WebKit

private final class OssiaNativePlugin: Plugin {
    private weak var webView: WKWebView?
    private let exports = ScoreExports()

    private var libraryHost: LibraryHost?

    @objc func library(_ invoke: Invoke) throws {
        let request = try invoke.parseArgs(LibraryRequest.self)
        DispatchQueue.main.async {
            if let actions = request.actions {
                guard let web = self.webView, let parent = web.window?.rootViewController else {
                    invoke.reject("noWindow")
                    return
                }
                self.libraryHost?.detach()
                self.libraryHost = LibraryHost(parent: parent, web: web,
                                               state: request.state, actions: actions)
            } else if let host = self.libraryHost {
                host.update(request.state)
            } else {
                invoke.reject("noLibrary")
                return
            }
            invoke.resolve()
        }
    }

    @objc func thumbnail(_ invoke: Invoke) throws {
        let reply = try invoke.parseArgs(ThumbnailReply.self)
        DispatchQueue.main.async {
            self.libraryHost?.model.thumbnails.receive(reply)
            invoke.resolve()
        }
    }

    @objc func share(_ invoke: Invoke) throws {
        try exports.handle(invoke)
    }

    override func load(webview: WKWebView) {
        webView = webview
    }

    @objc func scan(_ invoke: Invoke) throws {
        try ScoreScanner.present(invoke, in: webView)
    }
}

/// Entry point registered by the Tauri iOS host.
@_cdecl("init_plugin_ossia_native")
public func initPlugin() -> Plugin {
    OssiaNativePlugin()
}
