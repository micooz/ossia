use super::*;
use block2::StackBlock;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAlert, NSAlertSecondButtonReturn, NSAppearance, NSAppearanceCustomization,
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSImage,
    NSModalPanelRunLoopMode,
};
use objc2_foundation::{NSData, NSRunLoop, NSString, NSTimer};
use std::ptr::NonNull;

pub(super) fn show(prompt: Prompt, cancelled: Arc<AtomicBool>) -> bool {
    let Some(main) = MainThreadMarker::new() else {
        return false;
    };
    if cancelled.load(Ordering::Acquire) {
        return false;
    }
    let app = NSApplication::sharedApplication(main);
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str(prompt.title));
    alert.setInformativeText(&NSString::from_str(&prompt.body));
    let icon = NSData::with_bytes(include_bytes!("../../icons/128x128@2x.png"));
    if let Some(icon) = NSImage::initWithData(NSImage::alloc(), &icon) {
        // SAFETY: AppKit copies this initialized image on the main thread.
        unsafe { alert.setIcon(Some(&icon)) };
    }
    let deny = alert.addButtonWithTitle(&NSString::from_str(prompt.deny));
    deny.setKeyEquivalent(&NSString::from_str("\x1b"));
    alert.addButtonWithTitle(&NSString::from_str(prompt.allow));
    let window = alert.window();
    // SAFETY: these AppKit constants are present on all supported macOS versions.
    let appearance = unsafe {
        match prompt.theme {
            UiTheme::Light => NSAppearance::appearanceNamed(NSAppearanceNameAqua),
            UiTheme::Dark => NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua),
            UiTheme::System => None,
        }
    };
    window.setAppearance(appearance.as_deref());
    let abort = cancelled.clone();
    let application = app.clone();
    let tick = StackBlock::new(move |_: NonNull<NSTimer>| {
        if abort.load(Ordering::Acquire) && application.modalWindow().as_deref() == Some(&window) {
            application.abortModal();
        }
    });
    // SAFETY: the timer is confined to the modal main run loop and invalidated
    // before returning. Never abort a nested file picker or unrelated alert.
    let timer = unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(0.2, true, &tick);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSModalPanelRunLoopMode);
        timer
    };
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    let result = alert.runModal();
    timer.invalidate();
    result == NSAlertSecondButtonReturn && !cancelled.load(Ordering::Acquire)
}
