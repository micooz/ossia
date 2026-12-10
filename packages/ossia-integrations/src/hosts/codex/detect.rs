use super::*;

pub(super) fn detect_with_env(
    paths: &HostPaths,
    resolver: &command::AgentEnvironment,
) -> Result<Option<DetectedAgent>, AppError> {
    let env = command::host_env("CODEX_HOME", &paths.codex_home);
    let Some((executable, env, text)) = resolver.detect(
        "codex",
        paths.codex_bin.as_deref(),
        candidates(),
        env,
        &["plugin", "--help"],
    )?
    else {
        return Ok(None);
    };
    let version = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .and_then(|line| line.split_whitespace().last())
        .unwrap_or_default()
        .to_string();
    Ok(Some(DetectedAgent {
        command: executable.clone(),
        command_args: Vec::new(),
        executable,
        version,
        config_root: paths.codex_home.clone(),
        profile: "default",
        env,
    }))
}

fn candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    #[cfg(target_os = "macos")]
    {
        paths.extend(scan::mac_app(
            "ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
        ));
        paths.extend(scan::mac_app("Codex.app/Contents/MacOS/codex"));
    }
    paths.extend(scan::common_bin("codex"));
    #[cfg(windows)]
    {
        paths.extend(msix_candidates(msix::package_roots()));
        for root in scan::program_files("ChatGPT") {
            paths.push(root.join("resources/codex-cli/codex.exe"));
            paths.push(root.join("codex.exe"));
        }
    }
    paths
}

#[cfg(any(windows, test))]
fn msix_candidates(roots: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    roots
        .into_iter()
        .map(|root| root.join("app/resources/codex.exe"))
        .collect()
}

#[cfg(windows)]
mod msix;

#[cfg(test)]
#[path = "../../../tests/hosts/codex/detect.rs"]
mod tests;
