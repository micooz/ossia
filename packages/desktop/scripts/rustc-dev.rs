use std::{
    env,
    ffi::OsString,
    path::Path,
    process::{Command, ExitCode},
};

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("desktop rustc wrapper: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<u8, Box<dyn std::error::Error>> {
    let mut arguments = env::args_os().skip(1);
    let rustc = arguments.next().ok_or("missing rustc executable")?;
    let args: Vec<OsString> = arguments.collect();
    let option = |name: &str| {
        args.windows(2)
            .find(|pair| pair[0] == name)
            .map(|pair| pair[1].as_os_str())
    };
    if option("--crate-name").is_some_and(|value| value == "ossia_desktop")
        && option("--crate-type").is_some_and(|value| value == "bin")
    {
        let out_dir = Path::new(option("--out-dir").ok_or("missing Rust output directory")?);
        if out_dir.file_name().is_none_or(|name| name != "deps") {
            return Err("unexpected Rust output directory".into());
        }
        let executable = out_dir
            .parent()
            .ok_or("missing profile directory")?
            .join("ossia-desktop.exe");
        let script =
            env::var_os("OSSIA_STOP_DEV_MCP_SCRIPT").ok_or("missing MCP cleanup script")?;
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(script)
            .arg("-Executable")
            .arg(executable)
            .status()?;
        if !status.success() {
            return Ok(1);
        }
    }
    let previous = env::var_os("OSSIA_PREVIOUS_RUSTC_WRAPPER").filter(|value| !value.is_empty());
    let mut command = if let Some(previous) = previous {
        let mut command = Command::new(previous);
        command.arg(rustc);
        command
    } else {
        Command::new(rustc)
    };
    let status = command.args(args).status()?;
    Ok(status.code().unwrap_or(1).try_into().unwrap_or(1))
}
