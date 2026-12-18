use crate::agent::Client;
use crate::*;
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "../../../tests/hosts/opencode/detect.rs"]
mod tests;

pub(super) fn major(client: &Client) -> Option<u32> {
    client.version.split('.').next()?.parse().ok()
}

pub(crate) fn config_root(paths: &HostPaths) -> PathBuf {
    resolve_root(
        &paths.workbuddy_home,
        absolute_env("OPENCODE_CONFIG_DIR"),
        absolute_env("XDG_CONFIG_HOME"),
    )
}

fn resolve_root(home: &Path, explicit: Option<PathBuf>, xdg: Option<PathBuf>) -> PathBuf {
    explicit.unwrap_or_else(|| xdg.unwrap_or_else(|| home.join(".config")).join("opencode"))
}

fn version(output: &str) -> String {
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

pub(super) fn clients(
    paths: &HostPaths,
    resolver: &command::AgentEnvironment,
) -> Result<Vec<Client>, AppError> {
    let home = &paths.workbuddy_home;
    let mut clients = Vec::new();
    if let Some(client) = desktop(home) {
        clients.push(client);
    }
    let bin = home.join(".opencode/bin").join(if cfg!(windows) {
        "opencode.exe"
    } else {
        "opencode"
    });
    let cli = resolver.detect(
        "opencode",
        None,
        scan::common_bin("opencode").into_iter().chain([bin]),
        Default::default(),
        &[],
    );
    match cli {
        Ok(Some((executable, _, output))) => {
            // The Linux desktop package may also own /usr/bin/opencode.
            if output.starts_with("opencode-rune ")
                || clients.iter().any(|c| c.executable == executable)
            {
                if let Some(desktop) = clients.first_mut() {
                    desktop.version = version(&output);
                } else {
                    clients.push(Client {
                        name: "OpenCode Desktop",
                        executable,
                        version: version(&output),
                    });
                }
            } else {
                clients.push(Client {
                    name: "OpenCode CLI",
                    executable,
                    version: version(&output),
                });
            }
        }
        Err(error) if clients.is_empty() => return Err(error),
        _ => {}
    }
    Ok(clients)
}

#[cfg(target_os = "macos")]
fn desktop(home: &Path) -> Option<Client> {
    [PathBuf::from("/Applications"), home.join("Applications")]
        .into_iter()
        .find_map(|dir| mac_bundle(&dir))
}

#[cfg(target_os = "macos")]
fn mac_bundle(dir: &Path) -> Option<Client> {
    let root = dir.join("OpenCode.app/Contents");
    let info = plist::Value::from_file(root.join("Info.plist")).ok()?;
    let info = info.as_dictionary()?;
    let executable = root
        .join("MacOS")
        .join(info.get("CFBundleExecutable")?.as_string()?);
    executable.is_file().then(|| Client {
        name: "OpenCode Desktop",
        executable,
        version: info
            .get("CFBundleShortVersionString")
            .and_then(plist::Value::as_string)
            .unwrap_or_default()
            .to_owned(),
    })
}

#[cfg(not(target_os = "macos"))]
fn desktop(_home: &Path) -> Option<Client> {
    #[cfg(windows)]
    let candidates = scan::program_files("OpenCode")
        .into_iter()
        .flat_map(|root| ["opencode-desktop.exe", "OpenCode.exe"].map(|file| root.join(file)));
    #[cfg(not(windows))]
    let candidates = [
        "/opt/OpenCode/ai.opencode",
        "/opt/OpenCode/opencode-desktop",
        "/usr/bin/opencode-desktop",
        "/usr/lib/opencode-desktop/opencode-desktop",
    ]
    .into_iter()
    .map(PathBuf::from)
    .chain([_home.join("Applications/OpenCode.AppImage")]);
    let executable = candidates
        .filter_map(|file| file.canonicalize().ok())
        .find(|file| file.is_file())?;
    #[cfg(windows)]
    let version = windows_version(&executable).unwrap_or_default();
    #[cfg(not(windows))]
    let version = String::new();
    Some(Client {
        name: "OpenCode Desktop",
        executable,
        version,
    })
}

// Read the PE version resource without starting the GUI or its updater.
#[cfg(windows)]
fn windows_version(executable: &Path) -> Option<String> {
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
