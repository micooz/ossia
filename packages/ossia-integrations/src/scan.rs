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
pub(crate) fn program_files(name: &str) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join("AppData/Local"));
    }
    for key in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"] {
        if let Some(root) = std::env::var_os(key) {
            roots.push(PathBuf::from(root));
        }
    }
    let mut paths = Vec::new();
    for root in roots {
        paths.push(root.join("Programs").join(name));
        paths.push(root.join(name));
    }
    paths
}

#[cfg(test)]
#[path = "../tests/scan.rs"]
mod tests;
