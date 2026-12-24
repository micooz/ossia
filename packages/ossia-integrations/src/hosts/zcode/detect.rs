use crate::{agent::Client, *};

pub(super) fn root(paths: &HostPaths) -> PathBuf {
    paths.user_home().join(".zcode")
}

pub(super) fn client(
    paths: &HostPaths,
    resolver: &command::AgentEnvironment,
) -> Result<Option<Client>, AppError> {
    // The desktop package may put its GUI executable on PATH as zcode.
    if let Some(app) = desktop(paths.user_home()) {
        return Ok(Some(app));
    }
    let root = root(paths);
    super::registration::validate_root(&root)?;
    let cli = resolver.detect(
        "zcode",
        None,
        scan::common_bin("zcode")
            .into_iter()
            .chain([root.join("bin/zcode"), root.join("cli/bin/zcode")]),
        Default::default(),
        &[],
    )?;
    Ok(cli.map(|(executable, _, output)| Client {
        name: "ZCode CLI",
        executable,
        version: scan::cli_version(&output),
    }))
}

fn desktop(home: &Path) -> Option<Client> {
    let name = "ZCode";
    #[cfg(target_os = "macos")]
    {
        [PathBuf::from("/Applications"), home.join("Applications")]
            .into_iter()
            .find_map(|dir| {
                scan::mac_bundle(&dir.join("ZCode.app/Contents"), "dev.zcode.app", name)
            })
    }
    #[cfg(windows)]
    {
        let _ = home;
        let (dirs, exes) = (
            ["ZCode", "Z Code", "Z-Code"],
            ["ZCode.exe", "Z Code.exe", "Z-Code.exe"],
        );
        let executable = dirs
            .into_iter()
            .flat_map(|dir| scan::desktop_candidates(dir, exes))
            .find(|p| p.is_file())?;
        Some(Client {
            name,
            version: scan::windows_version(&executable).unwrap_or_default(),
            executable,
        })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let paths = ["ZCode/zcode", "ZCode/ZCode", "zcode/zcode"];
        let executable = [
            PathBuf::from("/opt"),
            home.join(".local/opt"),
            home.join("Applications"),
        ]
        .into_iter()
        .flat_map(|root| paths.map(|p| root.join(p)))
        .find(|p| p.is_file())?;
        Some(Client {
            name,
            executable,
            version: String::new(),
        })
    }
}
