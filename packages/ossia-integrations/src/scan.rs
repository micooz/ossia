#[cfg(any(windows, test))]
use std::path::Path;
use std::path::PathBuf;

#[cfg(target_os = "macos")]
pub(crate) fn mac_app(relative: &str) -> Vec<PathBuf> {
    let mut paths = vec![PathBuf::from("/Applications").join(relative)];
    if let Some(home) = dirs::home_dir() {
        paths.push(home.join("Applications").join(relative));
    }
    paths
}

pub(crate) fn cli_version(output: &str) -> String {
    output
        .split_whitespace()
        .map(|word| word.trim_start_matches('v'))
        .find(|word| {
            word.split_once('.')
                .is_some_and(|(major, _)| major.parse::<u32>().is_ok())
        })
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn common_bin(name: &str) -> Vec<PathBuf> {
    #[cfg(windows)]
    let mut paths = Vec::new();
    #[cfg(not(windows))]
    let mut paths = vec![
        PathBuf::from("/opt/homebrew/bin").join(name),
        PathBuf::from("/usr/local/bin").join(name),
        PathBuf::from("/usr/bin").join(name),
    ];
    if let Some(home) = dirs::home_dir() {
        paths.push(home.join(".local/bin").join(name));
        paths.push(home.join("bin").join(name));
    }
    paths
}

#[cfg(any(windows, test))]
pub(crate) fn windows_extensions(base: &Path) -> [PathBuf; 4] {
    ["exe", "com", "cmd", "bat"].map(|ext| base.with_extension(ext))
}

#[cfg(any(windows, test))]
pub(crate) fn windows_candidates(
    paths: impl IntoIterator<Item = PathBuf>,
    name: &str,
    app_data: Option<PathBuf>,
) -> Vec<PathBuf> {
    // Keep existing packaged launchers ahead of newly discovered shims.
    let mut exact = Vec::new();
    let mut expanded = Vec::new();
    for path in paths {
        if path.extension().is_none() {
            expanded.extend(windows_extensions(&path));
        } else {
            if path.extension().is_some_and(|ext| ext == "exe") {
                expanded.extend(windows_extensions(&path).into_iter().skip(1));
            }
            exact.push(path);
        }
    }
    expanded.retain(|path| !exact.contains(path));
    exact.extend(expanded);
    if let Some(root) = app_data.filter(|p| p.is_absolute()) {
        exact.extend(windows_extensions(&root.join("npm").join(name)));
    }
    exact
}

#[cfg(windows)]
pub(crate) fn installation_roots(home: Option<&Path>) -> Vec<PathBuf> {
    let local = home.map(|p| p.join("AppData/Local"));
    let system = [
        "LOCALAPPDATA",
        "PROGRAMFILES",
        "PROGRAMFILES(X86)",
        "PROGRAMW6432",
    ]
    .into_iter()
    .filter_map(std::env::var_os)
    .map(PathBuf::from);
    let mut roots = Vec::new();
    for base in local.into_iter().chain(system).filter(|p| p.is_absolute()) {
        for dir in [base.join("Programs"), base] {
            if !roots.contains(&dir) {
                roots.push(dir);
            }
        }
    }
    roots
}

#[cfg(windows)]
pub(crate) fn program_files(name: &str) -> Vec<PathBuf> {
    installation_roots(dirs::home_dir().as_deref())
        .into_iter()
        .map(|root| root.join(name))
        .collect()
}

#[cfg(windows)]
pub(crate) fn desktop_candidates<const N: usize>(
    app: &str,
    executables: [&'static str; N],
) -> impl Iterator<Item = PathBuf> {
    program_files(app)
        .into_iter()
        .flat_map(move |dir| executables.map(|exe| dir.join(exe)))
}

// Read the PE version resource without starting the GUI or its updater.
#[cfg(windows)]
pub(crate) fn windows_version(executable: &Path) -> Option<String> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    let name: Vec<_> = executable.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: name is NUL-terminated and buf remains alive while reading the returned pointer.
    unsafe {
        let size = GetFileVersionInfoSizeW(name.as_ptr(), ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(name.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let mut value = ptr::null_mut();
        let mut length = 0;
        if VerQueryValueW(
            buf.as_ptr().cast(),
            [92u16, 0].as_ptr(),
            &mut value,
            &mut length,
        ) == 0
            || value.is_null()
            || (length as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = value.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        let (ms, ls) = (info.dwFileVersionMS, info.dwFileVersionLS);
        Some(format!("{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16))
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn mac_bundle(
    root: &std::path::Path,
    identifier: &str,
    name: &'static str,
) -> Option<crate::agent::Client> {
    let plist = plist::Value::from_file(root.join("Info.plist")).ok()?;
    let info = plist.as_dictionary()?;
    if info.get("CFBundleIdentifier")?.as_string()? != identifier {
        return None;
    }
    let executable = root
        .join("MacOS")
        .join(info.get("CFBundleExecutable")?.as_string()?);
    executable.is_file().then(|| crate::agent::Client {
        name,
        executable,
        version: info
            .get("CFBundleShortVersionString")
            .and_then(plist::Value::as_string)
            .unwrap_or_default()
            .to_owned(),
    })
}

#[cfg(test)]
#[path = "../tests/scan.rs"]
mod tests;
