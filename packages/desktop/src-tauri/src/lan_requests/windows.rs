use super::*;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{
        Controls::*,
        WindowsAndMessaging::{PostMessageW, SetForegroundWindow},
    },
};

const DENY: i32 = 100;
const ALLOW: i32 = 101;

unsafe extern "system" fn update(
    hwnd: HWND,
    notification: u32,
    _: WPARAM,
    _: LPARAM,
    data: isize,
) -> i32 {
    // SAFETY: TaskDialogIndirect calls this only while the parent stack owns
    // the cancellation flag. The HWND always identifies this dialog.
    unsafe {
        match notification as i32 {
            TDN_CREATED => {
                SetForegroundWindow(hwnd);
            }
            TDN_TIMER if (*(data as *const AtomicBool)).load(Ordering::Acquire) => {
                PostMessageW(hwnd, TDM_CLICK_BUTTON as u32, DENY as usize, 0);
            }
            _ => {}
        }
    }
    0
}

pub(super) fn show(prompt: Prompt, cancelled: Arc<AtomicBool>) -> bool {
    if cancelled.load(Ordering::Acquire) {
        return false;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide(prompt.title);
    let description = wide(&prompt.body);
    let allow = wide(prompt.allow);
    let deny = wide(prompt.deny);
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: DENY,
            pszButtonText: deny.as_ptr(),
        },
        TASKDIALOG_BUTTON {
            nButtonID: ALLOW,
            pszButtonText: allow.as_ptr(),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_CALLBACK_TIMER | TDF_SIZE_TO_CONTENT,
        pszWindowTitle: windows_sys::core::w!("Ossia"),
        pszMainInstruction: title.as_ptr(),
        pszContent: description.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: DENY,
        pfCallback: Some(update),
        lpCallbackData: Arc::as_ptr(&cancelled) as isize,
        ..Default::default()
    };
    let mut selection = 0;
    // SAFETY: all UTF-16 strings, buttons and callback data live until the
    // synchronous dialog has closed. No management window parent is required.
    let result = unsafe {
        TaskDialogIndirect(
            &config,
            &mut selection,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    result == 0 && selection == ALLOW && !cancelled.load(Ordering::Acquire)
}
