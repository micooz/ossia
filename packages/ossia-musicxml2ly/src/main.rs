use ossia_musicxml2ly::{Error, Options, convert_with_diagnostics};
use std::ffi::OsStr;
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

const USAGE: &str = "Usage: ossia-musicxml2ly <input.musicxml> <output.ly> [--ignore-page-layout]";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (input, output, ignore_page_layout) = match args.as_slice() {
        [arg] if arg == "--help" || arg == "-h" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [input, output] => (input, output, false),
        [input, output, flag] if flag == OsStr::new("--ignore-page-layout") => {
            (input, output, true)
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let input = Path::new(input);
    let output = Path::new(output);
    let bytes = match fs::read(input) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("read {}: {error}", input.display());
            return ExitCode::FAILURE;
        }
    };
    let text = match ossia_musicxml2ly::decode_musicxml(&bytes)
        .and_then(|xml| convert_with_diagnostics(&xml, Options { ignore_page_layout }))
    {
        Ok(result) => {
            for item in result.diagnostics {
                eprintln!("warning: {item}");
            }
            result.source
        }
        Err(Error::Read(error)) => {
            eprintln!("MusicXML: {error}");
            return ExitCode::FAILURE;
        }
        Err(Error::Write(error)) => {
            eprintln!("LilyPond: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = fs::write(output, text) {
        eprintln!("write {}: {error}", output.display());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
