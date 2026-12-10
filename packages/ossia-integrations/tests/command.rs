use super::*;

#[cfg(unix)]
impl AgentEnvironment {
    pub(crate) fn with_path_loader(
        loader: impl Fn() -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            shell_path: std::sync::OnceLock::new(),
            path_loader: Box::new(loader),
        }
    }
}

#[cfg(unix)]
#[path = "command_unix.rs"]
mod unix;

#[cfg(windows)]
#[path = "command_windows.rs"]
mod windows;

#[test]
fn host_environment_paths_are_normalized() {
    let env = host_env(
        "OSSIA_ENGINE_ROOT",
        Path::new(r"\\?\E:\Projects\ossia\engine"),
    );
    assert_eq!(
        env.get("OSSIA_ENGINE_ROOT").map(String::as_str),
        Some(r"E:\Projects\ossia\engine")
    );
}
