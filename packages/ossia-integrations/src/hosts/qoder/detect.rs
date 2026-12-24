use super::*;
use crate::agent::Client;

#[derive(Default)]
pub(super) struct Installation {
    pub clients: Vec<ConfiguredClient>,
}

impl Installation {
    pub fn detected(&self) -> Option<DetectedAgent> {
        let ConfiguredClient {
            client: first,
            root,
        } = self.clients.first()?;
        Some(DetectedAgent {
            executable: first.executable.clone(),
            command: first.executable.clone(),
            command_args: vec![],
            version: first.version.clone(),
            config_root: root.clone(),
            profile: "default",
            env: Default::default(),
        })
    }
}

#[cfg(target_os = "macos")]
fn desktop(home: &Path) -> Option<Client> {
    mac_desktop([PathBuf::from("/Applications"), home.join("Applications")])
}

#[cfg(target_os = "macos")]
fn mac_desktop(dirs: impl IntoIterator<Item = PathBuf>) -> Option<Client> {
    dirs.into_iter().find_map(|dir| {
        let contents = dir.join("Qoder.app/Contents");
        let executable = contents.join("MacOS/Qoder");
        if !executable.is_file() {
            return None;
        }
        let plist = plist::Value::from_file(contents.join("Info.plist")).ok()?;
        let info = plist.as_dictionary()?;
        if info.get("CFBundleIdentifier")?.as_string()? != "com.qoder.app" {
            return None;
        }
        Some(Client {
            name: "Qoder Desktop",
            executable,
            version: info
                .get("CFBundleShortVersionString")
                .and_then(|v| v.as_string())
                .unwrap_or_default()
                .into(),
        })
    })
}

#[cfg(windows)]
fn desktop(_home: &Path) -> Option<Client> {
    let executable =
        scan::desktop_candidates("Qoder", ["Qoder.exe"]).find(|file| is_windows_desktop(file))?;
    Some(Client {
        name: "Qoder Desktop",
        version: scan::windows_version(&executable).unwrap_or_default(),
        executable,
    })
}

#[cfg(any(windows, test))]
fn is_windows_desktop(executable: &Path) -> bool {
    let Some(dir) = executable.parent() else {
        return false;
    };
    // The VS Code based IDE ships resources/app/product.json instead.
    executable.is_file()
        && dir.join("resources/app.asar").is_file()
        && !dir.join("resources/app/product.json").exists()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn desktop(_home: &Path) -> Option<Client> {
    None
}

fn is_cli_help(help: &str) -> bool {
    (help.contains("qodercli mcp") || help.contains("qoder mcp"))
        && help.contains("add")
        && help.contains("list")
}

fn cli(home: &Path, resolver: &command::AgentEnvironment) -> Result<Option<Client>, AppError> {
    for name in ["qodercli", "qoder"] {
        let bin = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let candidates = scan::common_bin(&bin).into_iter().chain([
            home.join(".local/bin").join(&bin),
            home.join(".qoder/bin").join(name).join(&bin),
        ]);
        if let Some((executable, env, version)) =
            resolver.detect(name, None, candidates, Default::default(), &[])?
        {
            // The IDE shell launcher prints a VS Code version, commit and architecture.
            if version.trim().lines().count() != 1 {
                continue;
            }
            let help = command::scanning(|| {
                command::run(&executable, &command::arguments(&["mcp", "--help"]), &env)
            })?;
            if is_cli_help(&help) {
                return Ok(Some(Client {
                    name: "Qoder CLI",
                    executable,
                    version: version.trim().into(),
                }));
            }
        }
    }
    Ok(None)
}

pub(super) fn scan(
    home: &Path,
    resolver: &command::AgentEnvironment,
) -> Result<Installation, AppError> {
    let mut found = Installation::default();
    let default = home.join(".qoder");
    if let Some(client) = desktop(home) {
        found.clients.push(ConfiguredClient {
            client,
            root: absolute_path(&default, "Qoder Desktop")?,
        });
    }
    if let Some(client) = cli(home, resolver)? {
        let root = std::env::var_os("QODER_CONFIG_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or(default);
        found.clients.push(ConfiguredClient {
            client,
            root: absolute_path(&root, "QODER_CONFIG_DIR")?,
        });
    }
    Ok(found)
}

#[cfg(test)]
#[path = "../../../tests/hosts/qoder/detect.rs"]
mod tests;
