import Tauri
import UIKit

// Tauri serializes plugin calls on its IPC queue. Stage one sheet at a time so
// the web view can release each canvas before requesting the following page.
final class ScoreExports {
    private struct Request: Decodable {
        enum Action: String, Decodable { case start, page, present, cancel }
        let action: Action
        let id: UUID
        let title: String?
        let png: Data?
        let pdf: Bool?
        let password: String?
    }

    private var current: ExportDocument?

    func handle(_ invoke: Invoke) throws {
        let request = try invoke.parseArgs(Request.self)
        if request.action == .start, let title = request.title, let pdf = request.pdf {
            current = try ExportDocument(request.id, title, pdf, request.password ?? "")
            invoke.resolve()
            return
        }
        guard let document = current, document.id == request.id else {
            invoke.reject("unknownExport")
            return
        }
        switch request.action {
        case .cancel:
            current = nil
            invoke.resolve()
        case .page:
            guard let png = request.png else {
                invoke.reject("missingPage")
                return
            }
            try document.append(png)
            invoke.resolve()
        case .present:
            current = nil
            let files = try document.files()
            DispatchQueue.main.async {
                guard let host = invoke.presentingViewController() else {
                    invoke.reject("noWindow")
                    return
                }
                let sheet = UIActivityViewController(activityItems: files, applicationActivities: nil)
                if let popover = sheet.popoverPresentationController {
                    popover.sourceView = host.view
                    popover.sourceRect = CGRect(x: host.view.bounds.midX, y: host.view.bounds.midY,
                                                width: 1, height: 1)
                    popover.permittedArrowDirections = []
                }
                sheet.completionWithItemsHandler = { [document] _, completed, _, error in
                    // The system may still read the URLs until the share sheet closes.
                    withExtendedLifetime(document) {
                        if error != nil {
                            invoke.reject("shareFailed")
                        } else {
                            invoke.resolve(["completed": completed])
                        }
                    }
                }
                host.present(sheet, animated: true)
            }
        case .start:
            invoke.reject("invalidExport")
        }
    }
}
