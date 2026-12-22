//! Chrome's drag image can trail trackpad movement on macOS. Track the
//! preview with the live pointer and leave drop handling to WebKit.
use block2::StackBlock;
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{Bool, ProtocolObject},
    AnyThread, ClassType, DeclaredClass, MainThreadOnly, Message,
};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSDragOperation, NSDraggingDestination, NSDraggingInfo,
    NSDraggingItem, NSDraggingItemEnumerationOptions, NSImage, NSImageView, NSPasteboardTypeHTML,
    NSPasteboardTypeString, NSView,
};
use objc2_foundation::{
    NSArray, NSData, NSDataBase64DecodingOptions, NSDictionary, NSObjectProtocol, NSPoint,
    NSRunLoop, NSRunLoopCommonModes, NSSize, NSString, NSTimer,
};
use std::{cell::Cell, ptr::NonNull, rc::Rc};

type DragInfo = ProtocolObject<dyn NSDraggingInfo>;

/// The image and grab point come from the same drag event. Only their
/// difference is stable when AppKit is delivering a backlog of positions.
fn preview_origin(image: NSPoint, grab: NSPoint, mouse: NSPoint) -> NSPoint {
    NSPoint::new(mouse.x + (image.x - grab.x), mouse.y + (image.y - grab.y))
}

struct Preview {
    view: Retained<NSImageView>,
    timer: Retained<NSTimer>,
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.timer.invalidate();
        self.view.removeFromSuperview();
    }
}

fn image_data(html: &str) -> Option<&str> {
    let (_, url) = html.split_once("data-ossia-preview=\"data:image/png;base64,")?;
    let (encoded, _) = url.split_once('"')?;
    Some(encoded)
}

// Match the 2x canvas in addMacScorePreview. Check IHDR before decoding
// an external drag and never interpret HTML, SVG or remote image URLs.
fn valid_preview_header(data: &[u8]) -> bool {
    data.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        && data.get(16..20) == Some(360_u32.to_be_bytes().as_slice())
        && data.get(20..24) == Some(292_u32.to_be_bytes().as_slice())
}

fn read_image(info: &DragInfo) -> Option<Retained<NSImage>> {
    // SAFETY: AppKit exports this immutable pasteboard type on macOS.
    let html = info
        .draggingPasteboard()
        .stringForType(unsafe { NSPasteboardTypeHTML })?;
    if html.length() > 640 * 1024 {
        return None;
    }
    let html = html.to_string();
    let encoded = image_data(&html)?;
    let data = NSData::initWithBase64EncodedString_options(
        NSData::alloc(),
        &NSString::from_str(encoded),
        NSDataBase64DecodingOptions::empty(),
    )?;
    if !valid_preview_header(&data.to_vec()) {
        return None;
    }
    let image = NSImage::initWithData(NSImage::alloc(), &data)?;
    if !image.isValid() {
        return None;
    }
    image.setSize(NSSize::new(128.0, 104.0));
    Some(image)
}

impl Preview {
    fn attach(parent: &NSView, info: &DragInfo) -> Option<Self> {
        let window = parent.window()?;
        let image = read_image(info)?;
        let view = NSImageView::imageViewWithImage(&image, parent.mtm());
        view.setFrameSize(image.size());
        view.setWantsLayer(true);
        let grab = parent.convertPoint_fromView(info.draggingLocation(), None);
        let result = Rc::new(Cell::new(None));
        let output = result.clone();
        let visit = StackBlock::new(
            move |item: NonNull<NSDraggingItem>, index: isize, _: NonNull<Bool>| {
                if index != 0 {
                    return;
                }
                // SAFETY: AppKit provides this item only for the synchronous enumeration.
                let item = unsafe { item.as_ref() };
                let frame = item.draggingFrame();
                if frame.is_empty() {
                    return;
                }
                // SAFETY: Suppress the system image only for this destination.
                // AppKit restores it automatically on exit.
                unsafe { item.setDraggingFrame_contents(frame, None) };
                output.set(Some(frame.origin));
            },
        );
        // SAFETY: NSString conforms to NSPasteboardReading. The enumeration is
        // synchronous on the main thread, with no extra pasteboard options.
        unsafe {
            info.enumerateDraggingItemsWithOptions_forView_classes_searchOptions_usingBlock(
                NSDraggingItemEnumerationOptions::empty(),
                Some(parent),
                &NSArray::from_slice(&[NSString::class()]),
                &NSDictionary::new(),
                &visit,
            );
        }
        let origin = result.take()?;
        let mouse = parent.convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
        view.setFrameOrigin(preview_origin(origin, grab, mouse));
        parent.addSubview(&view);
        let moving = view.clone();
        let tick = StackBlock::new(move |_: NonNull<NSTimer>| {
            // SAFETY: the preview is attached and removed on the main thread.
            let Some(parent) = (unsafe { moving.superview() }) else {
                return;
            };
            let Some(window) = parent.window() else {
                return;
            };
            let mouse =
                parent.convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
            moving.setFrameOrigin(preview_origin(origin, grab, mouse));
        });
        // SAFETY: The timer is created, scheduled and invalidated exclusively
        // on the main run loop. Common modes include AppKit drag tracking.
        let timer = unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(1.0 / 120.0, true, &tick);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            timer
        };
        Some(Self { view, timer })
    }
}

struct Destination {
    webview: Retained<NSView>,
    preview: Cell<Option<Preview>>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[name = "OssiaScoreDropView"]
    #[ivars = Destination]
    struct ScoreDropView;

    unsafe impl NSObjectProtocol for ScoreDropView {}

    impl ScoreDropView {
        // Normal mouse input, including the start of a drag, belongs to the web view.
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, _point: NSPoint) -> Option<Retained<NSView>> {
            None
        }
    }

    unsafe impl NSDraggingDestination for ScoreDropView {
        #[unsafe(method(draggingEntered:))]
        fn entered(&self, info: &DragInfo) -> NSDragOperation {
            let destination = self.ivars();
            destination.preview.take();
            let operation = destination.webview.draggingEntered(info);
            if is_score(info) {
                destination.preview.set(Preview::attach(self, info));
            }
            operation
        }

        #[unsafe(method(draggingUpdated:))]
        fn updated(&self, info: &DragInfo) -> NSDragOperation {
            self.ivars().webview.draggingUpdated(info)
        }

        #[unsafe(method(draggingExited:))]
        fn exited(&self, info: Option<&DragInfo>) {
            self.ivars().preview.take();
            self.ivars().webview.draggingExited(info);
        }

        #[unsafe(method(draggingEnded:))]
        fn ended(&self, _info: &DragInfo) {
            self.ivars().preview.take();
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare(&self, info: &DragInfo) -> bool {
            self.ivars().webview.prepareForDragOperation(info)
        }

        #[unsafe(method(performDragOperation:))]
        fn perform(&self, info: &DragInfo) -> bool {
            self.ivars().preview.take();
            self.ivars().webview.performDragOperation(info)
        }
    }
);

fn is_score(info: &DragInfo) -> bool {
    if info.draggingSource().is_some()
        || !info
            .draggingSourceOperationMask()
            .contains(NSDragOperation::Copy)
    {
        return false;
    }
    let board = info.draggingPasteboard();
    // SAFETY: AppKit exports the string type as an immutable constant.
    let text_type = unsafe { NSPasteboardTypeString };
    board
        .stringForType(text_type)
        .is_some_and(|s| s.length() <= 512 && s.to_string().starts_with("ossia-score-v1 "))
}

pub(super) fn install(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|platform| {
        // SAFETY: Tauri runs this callback on the main thread and provides a
        // live WKWebView (an NSView subclass) for the duration of the callback.
        let webview: &NSView = unsafe { &*platform.inner().cast() };
        // WebKit installs its own subviews after navigation. A sibling above
        // the WebView stays the drag destination across reloads and resizes.
        // SAFETY: the attached web view and its parent are on the main thread.
        let Some(parent) = (unsafe { webview.superview() }) else {
            return;
        };
        let allocated = ScoreDropView::alloc(webview.mtm()).set_ivars(Destination {
            webview: webview.retain(),
            preview: Cell::default(),
        });
        // SAFETY: initialize the allocated NSView subclass with its sibling's frame.
        let view: Retained<ScoreDropView> =
            unsafe { msg_send![super(allocated), initWithFrame: webview.frame()] };
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        // SAFETY: this immutable pasteboard constant is available on all supported macOS versions.
        view.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeHTML }]));
        parent.addSubview(&view);
    })
}

#[cfg(test)]
#[path = "../../tests/window/score_drop.rs"]
mod tests;
