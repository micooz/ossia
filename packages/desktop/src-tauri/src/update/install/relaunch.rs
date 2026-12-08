//! Relaunch the application after an update.

use super::super::Result;
use std::{path::Path, process::Command};

pub fn relaunch(exe: &Path, home: &Path) -> Result<()> {
    let log = ossia_backend::diagnostics::prepare_relaunch_log(home)?;
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let script = super::relaunch_script(exe, std::process::id(), &log, &args);
    Command::new("/bin/sh").arg("-c").arg(script).spawn()?;
    Ok(())
}
