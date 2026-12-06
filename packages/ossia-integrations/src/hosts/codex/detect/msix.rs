use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, ptr};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
    Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
};

pub(super) fn package_roots() -> Vec<PathBuf> {
    let family: Vec<u16> = "OpenAI.Codex_2p2nqsd0c76g0\0".encode_utf16().collect();
    let mut count = 0;
    let mut length = 0;
    // The first call obtains the buffer sizes required for the current user.
    let status = unsafe {
        GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            ptr::null_mut(),
            &mut length,
            ptr::null_mut(),
        )
    };
    if status != ERROR_INSUFFICIENT_BUFFER || count == 0 {
        return Vec::new();
    }
    let mut names = vec![ptr::null_mut(); count as usize];
    let mut buffer = vec![0u16; length as usize];
    let status = unsafe {
        GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut length,
            buffer.as_mut_ptr(),
        )
    };
    if status != ERROR_SUCCESS {
        return Vec::new();
    }
    names
        .into_iter()
        .take(count as usize)
        .filter_map(package_path)
        .collect()
}

fn package_path(name: *mut u16) -> Option<PathBuf> {
    let mut length = 0;
    if unsafe { GetPackagePathByFullName(name, &mut length, ptr::null_mut()) }
        != ERROR_INSUFFICIENT_BUFFER
    {
        return None;
    }
    let mut path = vec![0u16; length as usize];
    if unsafe { GetPackagePathByFullName(name, &mut length, path.as_mut_ptr()) } != ERROR_SUCCESS {
        return None;
    }
    path.truncate(length.saturating_sub(1) as usize);
    Some(PathBuf::from(OsString::from_wide(&path)))
}
