//! Hand a verified update to Tauri's NSIS installer.

use super::super::{Error, Result};
use std::process::Command;

pub fn installer_args(restart: bool, current_args: &[String]) -> String {
    // Passive mode skips the wizard but keeps NSIS errors visible if Restart
    // Manager cannot close a process using the installed executable.
    let mut args = String::from("/P /UPDATE");
    if restart {
        args.push_str(" /R");
        if !current_args.is_empty() {
            args.push_str(" /ARGS ");
            args.push_str(
                &current_args
                    .iter()
                    .map(|arg| super::windows_quote(arg))
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
    }
    args
}

pub fn install(staged: &std::path::Path, restart: bool) -> Result<()> {
    let current_args = std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| Error::other("update restart arguments are not UTF-8"))
        })
        .collect::<Result<Vec<_>>>()?;
    let arguments = installer_args(restart, &current_args);
    let mut command = Command::new(staged);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.raw_arg(arguments);
    }
    #[cfg(not(windows))]
    command.arg(arguments);
    command.spawn().map_err(|error| {
        Error::other(format!(
            "cannot start the installer {}: {error}",
            staged.display()
        ))
    })?;
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/update/install/windows.rs"]
mod tests;
