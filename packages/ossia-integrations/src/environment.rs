use crate::hosts::{codex, dsh, workbuddy};
use crate::*;

/// Discovery inputs and explicit host overrides for native integrations.
#[derive(Debug, Clone)]
pub struct HostPaths {
    pub codex_home: PathBuf,
    pub dsh_home: PathBuf,
    /// User home for all hosts. Keep the original field name for callers constructing HostPaths.
    pub workbuddy_home: PathBuf,
    /// Bounded list of WorkBuddy application roots discovered by the caller.
    pub workbuddy_apps: Vec<PathBuf>,
    pub claude_bin: Option<PathBuf>,
    pub codex_bin: Option<PathBuf>,
    pub dsh_bin: Option<PathBuf>,
    pub launch_env: BTreeMap<String, String>,
}

impl HostPaths {
    /// User home used for host discovery, independent of the Ossia library.
    pub fn user_home(&self) -> &Path {
        &self.workbuddy_home
    }

    /// Resolve explicit overrides and default locations for this user.
    pub fn detected() -> Self {
        let user = dirs::home_dir().unwrap_or_default();
        let mut launch_env = BTreeMap::new();
        for key in ["OSSIA_ENGINE_ROOT", "OSSIA_STATIC_DIR"] {
            if let Some(value) = std::env::var_os(key) {
                let path = PathBuf::from(value);
                if path.is_absolute() {
                    launch_env.insert(key.to_string(), path_text(path));
                }
            }
        }
        Self {
            codex_home: codex::default_home(&user),
            dsh_home: dsh::default_home(&user),
            workbuddy_home: user.clone(),
            workbuddy_apps: workbuddy::app_candidates(&user),
            claude_bin: None,
            codex_bin: None,
            dsh_bin: None,
            launch_env,
        }
    }
}
