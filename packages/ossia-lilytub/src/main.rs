//! The `lilytub` engraver that Ossia's engine runs as a separate process.
//!
//! `lilytub --ossia-write-data <DIR>` writes the data tree compiled into the
//! binary (`scm/`, `ly/`, `fonts/`, `ps/`) to `DIR`; the engine installer uses
//! it to create `lilytub/share/lilytub`. Any other command line is LilyTub's.

use std::{ffi::OsString, path::Path, process::ExitCode};

#[global_allocator]
static GLOBAL: lilytub::Allocator = lilytub::Allocator;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [flag, dir] if flag == "--ossia-write-data" => {
            match lilytub::boot::write_data(Path::new(dir)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!(
                        "lilytub: cannot write data to {}: {error}",
                        Path::new(dir).display()
                    );
                    ExitCode::FAILURE
                }
            }
        }
        _ => lilytub::main(),
    }
}
