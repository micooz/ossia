import AVFoundation
import Tauri
import UIKit
import WebKit

private struct Labels: Decodable {
    let hint: String
    let cancel: String
}

enum ScoreScanner {
    static func present(_ invoke: Invoke, in webView: WKWebView?) throws {
        let labels = try invoke.parseArgs(Labels.self)
        AVCaptureDevice.requestAccess(for: .video) { granted in
            DispatchQueue.main.async {
                guard granted else {
                    invoke.reject("cameraDenied")
                    return
                }
                guard let host = webView?.window?.rootViewController,
                      host.presentedViewController == nil else {
                    invoke.reject("camera")
                    return
                }
                let scanner = ScannerController()
                scanner.modalPresentationStyle = .fullScreen
                scanner.labels = labels
                scanner.request = ScanRequest(invoke)
                host.present(scanner, animated: true)
            }
        }
    }
}

// Keep preview and controls in the same native view hierarchy, above the web view.
private final class ScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    var labels: Labels!
    var request: ScanRequest?
    private let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "dev.ossia.mobile.scanner")
    private let preview = AVCaptureVideoPreviewLayer()

    override var preferredStatusBarStyle: UIStatusBarStyle { .lightContent }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        preview.videoGravity = .resizeAspectFill
        preview.session = session
        view.layer.addSublayer(preview)

        let hint = UILabel()
        hint.text = labels.hint
        hint.textAlignment = .center
        hint.numberOfLines = 0
        hint.textColor = .white
        hint.font = .preferredFont(forTextStyle: .headline)
        hint.adjustsFontForContentSizeCategory = true
        hint.layer.shadowOpacity = 1
        hint.layer.shadowRadius = 4
        hint.layer.shadowOffset = CGSize(width: 0, height: 1)

        let cancel = UIButton(type: .system)
        var style = UIButton.Configuration.filled()
        style.baseBackgroundColor = .white
        style.baseForegroundColor = .black
        style.cornerStyle = .capsule
        style.title = labels.cancel
        style.buttonSize = .large
        cancel.configuration = style
        cancel.addTarget(self, action: #selector(cancelScan), for: .touchUpInside)

        for control in [hint, cancel] {
            control.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(control)
        }
        let safe = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            hint.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 24),
            hint.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -24),
            hint.topAnchor.constraint(equalTo: safe.topAnchor, constant: 28),
            cancel.centerXAnchor.constraint(equalTo: safe.centerXAnchor),
            cancel.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -28),
            cancel.heightAnchor.constraint(greaterThanOrEqualToConstant: 48),
            cancel.widthAnchor.constraint(greaterThanOrEqualToConstant: 108),
        ])
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        preview.frame = view.bounds
        guard let orientation = view.window?.windowScene?.interfaceOrientation,
              let direction = AVCaptureVideoOrientation(rawValue: orientation.rawValue),
              let connection = preview.connection, connection.isVideoOrientationSupported else { return }
        connection.videoOrientation = direction
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        NotificationCenter.default.addObserver(self, selector: #selector(cameraFailed),
            name: .AVCaptureSessionRuntimeError, object: session)
        NotificationCenter.default.addObserver(self, selector: #selector(cameraFailed),
            name: .AVCaptureSessionWasInterrupted, object: session)
        // Starting and stopping capture are blocking operations. Serialize them even
        // when the user cancels while the camera is still starting up.
        queue.async { [session] in
            let output = AVCaptureMetadataOutput()
            guard let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back),
                  let input = try? AVCaptureDeviceInput(device: device),
                  session.canAddInput(input) else { return self.cameraFailed() }
            session.addInput(input)
            guard session.canAddOutput(output) else { return self.cameraFailed() }
            session.addOutput(output)
            guard output.availableMetadataObjectTypes.contains(.qr) else { return self.cameraFailed() }
            output.metadataObjectTypes = [.qr]
            output.setMetadataObjectsDelegate(self, queue: .main)
            session.startRunning()
            DispatchQueue.main.async {
                self.view.setNeedsLayout()
                if !session.isRunning { self.finish(error: "camera") }
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self] in
            guard let self, !self.preview.isPreviewing else { return }
            self.finish(error: "camera")
        }
    }

    @objc private func cameraFailed() {
        DispatchQueue.main.async { self.finish(error: "camera") }
    }

    @objc private func cancelScan() {
        finish()
    }

    func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject],
                        from connection: AVCaptureConnection) {
        guard let code = objects.first as? AVMetadataMachineReadableCodeObject else { return }
        finish(content: code.stringValue ?? "")
    }

    private func finish(content: String? = nil, error: String? = nil) {
        guard let complete = request?.takeCompletion(content: content, error: error) else { return }
        NotificationCenter.default.removeObserver(self)
        queue.async { [session] in session.stopRunning() }
        dismiss(animated: true, completion: complete)
    }
}

// Claim the first scan, cancellation or camera failure before dismissal starts.
final class ScanRequest {
    private var pending: Invoke?

    init(_ invoke: Invoke) {
        pending = invoke
    }

    func takeCompletion(content: String? = nil, error: String? = nil) -> (() -> Void)? {
        guard let request = pending else { return nil }
        pending = nil
        return {
            if let error {
                request.reject(error)
            } else if let content {
                request.resolve(["content": content])
            } else {
                request.resolve(JsonObject())
            }
        }
    }
}
