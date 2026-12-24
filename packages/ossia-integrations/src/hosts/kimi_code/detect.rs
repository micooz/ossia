use crate::{agent::Client, *};

pub(super) fn root(paths: &HostPaths) -> PathBuf {
    absolute_env("KIMI_CODE_HOME").unwrap_or_else(|| paths.user_home().join(".kimi-code"))
}

pub(super) fn clients(
    paths: &HostPaths,
    resolver: &command::AgentEnvironment,
) -> Result<Vec<Client>, AppError> {
    let mut clients: Vec<_> = desktop(paths.user_home()).into_iter().collect();
    let bin = "kimi";
    let root = root(paths);
    super::registration::validate_root(&root)?;
    let cli = resolver.detect(
        bin,
        None,
        scan::common_bin(bin)
            .into_iter()
            .chain([root.join("bin").join(bin), root.join("cli/bin").join(bin)]),
        Default::default(),
        &[],
    );
    match cli {
        Ok(Some((executable, _, output)))
            if !clients.iter().any(|c| c.executable == executable) =>
        {
            let version = scan::cli_version(&output);
            // The retired Python CLI uses a different configuration root.
            if version.is_empty()
                || output.contains("kimi-cli, version")
                || version.starts_with("1.")
                || version.starts_with("0.")
            {
                return Ok(clients);
            }
            clients.push(Client {
                name: "Kimi Code CLI",
                executable,
                version,
            });
        }
        Err(error) if clients.is_empty() => return Err(error),
        _ => {}
    }

    Ok(clients)
}

fn desktop(home: &Path) -> Option<Client> {
    let name = "Kimi Code Desktop";
    #[cfg(target_os = "macos")]
    {
        [PathBuf::from("/Applications"), home.join("Applications")]
            .into_iter()
            .find_map(|dir| {
                scan::mac_bundle(
                    &dir.join("Kimi Code.app/Contents"),
                    "com.kimi.code.desktop",
                    name,
                )
            })
    }
    #[cfg(windows)]
    {
        let _ = home;
        let (dirs, exes) = (
            ["Kimi Code", "KimiCode", "kimi-code"],
            ["Kimi Code.exe", "KimiCode.exe", "kimi-code.exe"],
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
        let paths = [
            "Kimi Code/kimi-code",
            "kimi-code/kimi-code",
            "KimiCode/kimi-code",
        ];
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
