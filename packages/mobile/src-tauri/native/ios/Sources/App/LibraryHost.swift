import SwiftUI
import Tauri
import WebKit

// The same web view hosts background work in the library and the visible score
// in the detail controller. UIKit owns both transitions, including cancellation.
@MainActor
final class LibraryHost: NSObject, UINavigationControllerDelegate, UIGestureRecognizerDelegate {
    let model: LibraryModel
    private let library: UIHostingController<LibraryView>
    private let navigation: UINavigationController
    private let reader = UIViewController()
    private weak var web: WKWebView?
    private weak var container: UIView?
    private let edge = UIPanGestureRecognizer()
    private var interaction: UIPercentDrivenInteractiveTransition?
    private var awaitingClose = false

    init(parent: UIViewController, web: WKWebView, state: LibraryState, actions: Channel) {
        self.web = web
        container = web.superview
        model = LibraryModel(state, actions)
        library = UIHostingController(rootView: LibraryView(model: model))
        navigation = UINavigationController(rootViewController: library)
        super.init()

        // The parked WebView can repaint while SwiftUI's translucent bars are visible.
        navigation.view.backgroundColor = .systemGroupedBackground
        library.view.backgroundColor = .systemGroupedBackground
        navigation.setNavigationBarHidden(true, animated: false)
        parent.addChild(navigation)
        navigation.view.frame = parent.view.bounds
        navigation.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        parent.view.addSubview(navigation.view)
        navigation.didMove(toParent: parent)
        navigation.delegate = self
        navigation.interactivePopGestureRecognizer?.isEnabled = false
        edge.maximumNumberOfTouches = 1
        edge.delegate = self
        edge.addTarget(self, action: #selector(dragBack))
        web.addGestureRecognizer(edge)
        if #available(iOS 26.0, *) {
            // A swipe in the middle of the score belongs to the viewport.
            navigation.interactiveContentPopGestureRecognizer?.isEnabled = false
        }
        web.scrollView.contentInsetAdjustmentBehavior = .never
        reader.view.backgroundColor = .systemBackground
        update(state)
    }

    func update(_ state: LibraryState) {
        // Disabling every SwiftUI button for a local open or close dims the entire
        // visible list. Block input without publishing those intermediate snapshots.
        library.view.isUserInteractionEnabled = !state.navigating && !(awaitingClose && state.reading)
        if state.navigating { return }
        var next = state
        if state.reading { next.rows = model.state.rows }
        model.state = next
        if !state.reading { awaitingClose = false }
        reconcile()
    }

    private func reconcile() {
        guard let web, navigation.transitionCoordinator == nil, !awaitingClose else { return }
        let state = model.state
        if navigation.topViewController === library && state.reading {
            library.view.endEditing(true)
            web.accessibilityElementsHidden = false
            reader.view.frame = navigation.view.bounds
            reader.view.addSubview(web)
            web.frame = reader.view.bounds
            web.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            navigation.pushViewController(reader, animated: true)
        } else if navigation.topViewController === reader && state.returning && state.canGoBack {
            navigation.popViewController(animated: true)
        } else if !state.reading {
            web.accessibilityElementsHidden = true
        }
    }

    func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        let state = model.state
        let velocity = edge.velocity(in: navigation.view)
        return velocity.x > abs(velocity.y) && navigation.topViewController === reader
            && navigation.transitionCoordinator == nil
            && state.canGoBack && !state.busy && !state.returning
    }

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer,
                           shouldReceive touch: UITouch) -> Bool {
        touch.type == .direct && touch.location(in: web).x < model.state.backEdge
    }

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer,
                           shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
        true
    }

    @objc private func dragBack() {
        // The reader moves with the finger. Measure against the stationary navigation view.
        let width = max(navigation.view.bounds.width, 1)
        let progress = min(1, max(0, edge.translation(in: navigation.view).x / width))
        switch edge.state {
        case .began:
            interaction = UIPercentDrivenInteractiveTransition()
            interaction?.completionCurve = .easeOut
            if navigation.popViewController(animated: true) == nil { interaction = nil }
        case .changed:
            interaction?.update(progress)
        case .ended:
            let projected = progress + edge.velocity(in: navigation.view).x * 0.16 / width
            if projected > 0.5 && model.state.canGoBack {
                interaction?.finish()
            } else {
                interaction?.cancel()
            }
            interaction = nil
        case .cancelled, .failed:
            interaction?.cancel()
            interaction = nil
        default:
            break
        }
    }

    func navigationController(_ navigationController: UINavigationController,
                              animationControllerFor operation: UINavigationController.Operation,
                              from fromVC: UIViewController, to toVC: UIViewController)
        -> UIViewControllerAnimatedTransitioning? {
        operation == .pop && interaction != nil ? ReaderPop() : nil
    }

    func navigationController(_ navigationController: UINavigationController,
                              interactionControllerFor animationController: UIViewControllerAnimatedTransitioning)
        -> UIViewControllerInteractiveTransitioning? {
        interaction
    }

    private func parkWebView() {
        guard let web, let container else { return }
        container.insertSubview(web, at: 0)
        web.frame = container.bounds
        web.accessibilityElementsHidden = true
    }

    func navigationController(_ navigationController: UINavigationController,
                              didShow viewController: UIViewController, animated: Bool) {
        // UIKit also calls didShow(reader) when an interactive pop is cancelled.
        if viewController === library && web?.superview === reader.view {
            parkWebView()
            if model.state.canGoBack {
                library.view.isUserInteractionEnabled = false
                awaitingClose = true
                model.send("back")
            }
        }
        DispatchQueue.main.async { [weak self] in self?.reconcile() }
    }

    func detach() {
        if web?.superview === reader.view { parkWebView() }
        web?.removeGestureRecognizer(edge)
        navigation.delegate = nil
        navigation.willMove(toParent: nil)
        navigation.view.removeFromSuperview()
        navigation.removeFromParent()
    }
}

// UIKit's screen-edge recognizer competes with WKWebView. Drive an interactive
// pop from the reader's reserved edge and let UIKit finish or reverse the animation.
private final class ReaderPop: NSObject, UIViewControllerAnimatedTransitioning {
    func transitionDuration(using context: UIViewControllerContextTransitioning?) -> TimeInterval {
        0.33
    }

    func animateTransition(using context: UIViewControllerContextTransitioning) {
        guard let reader = context.view(forKey: .from),
              let library = context.view(forKey: .to),
              let destination = context.viewController(forKey: .to) else {
            context.completeTransition(false)
            return
        }
        let container = context.containerView
        let width = container.bounds.width
        library.frame = context.finalFrame(for: destination)
        container.insertSubview(library, belowSubview: reader)
        let shade = UIView(frame: library.bounds)
        shade.backgroundColor = .black
        shade.alpha = 0.12
        library.addSubview(shade)
        library.transform = CGAffineTransform(translationX: -width / 3, y: 0)
        UIView.animate(withDuration: transitionDuration(using: context), delay: 0,
                       options: .curveLinear) {
            reader.transform = CGAffineTransform(translationX: width, y: 0)
            library.transform = .identity
            shade.alpha = 0
        } completion: { _ in
            let finished = !context.transitionWasCancelled
            shade.removeFromSuperview()
            // Remove the outgoing view before resetting its transform. Otherwise
            // UIKit can briefly composite it at the origin over the restored list.
            if finished { reader.removeFromSuperview() }
            else { library.removeFromSuperview() }
            library.transform = .identity
            reader.transform = .identity
            context.completeTransition(finished)
        }
    }
}
