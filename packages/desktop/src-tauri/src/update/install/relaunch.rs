//! Relaunch the application after an update.

use super::super::Result;
use std::{path::Path, process::Command};

pub fn relaunch(exe: &Path, home: &Path) -> Result<()> {
    let log = ossia_backend::diagnostics::prepare_relaunch_log(home)?;
    let args = crate::website::relaunch_arguments().collect::<Vec<_>>();
    let script = super::relaunch_script(exe, std::process::id(), &log, &args);
    shell(&script).spawn()?;
    Ok(())
}

fn shell(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    // launchd reaps the login agent's process group when the old app exits.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command.arg("-c").arg(script);
    command
}

#[cfg(all(test, target_os = "macos"))]
#[path = "../../../tests/update/install/relaunch.rs"]
mod tests;
