#![cfg_attr(
    all(not(debug_assertions), feature = "gui"),
    windows_subsystem = "windows"
)]

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
mod copisteria_worker;

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
mod homr_worker;

fn main() {
    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "__homr_worker")
    {
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        if let Err(error) = homr_worker::run(&args) {
            eprintln!("homr worker: {error}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "__copisteria_worker")
    {
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        if let Err(error) = copisteria_worker::run(&args) {
            eprintln!("Copisteria worker: {error:#}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "__realesrgan_worker")
    {
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        if args.len() != 4 || !matches!(args[3].to_str(), Some("2" | "4")) {
            eprintln!("invalid Real-ESRGAN worker arguments");
            std::process::exit(1);
        }
        if let Err(error) = ossia_models::realesrgan::run(
            args[0].as_ref(),
            args[1].as_ref(),
            args[2].as_ref(),
            if args[3] == "2" { 2 } else { 4 },
        ) {
            eprintln!("Real-ESRGAN worker: {error:#}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "__pdf_worker")
    {
        if let Err(error) = ossia_backend::run_pdf_worker() {
            eprintln!("PDF worker: {error}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "__musicxml_worker")
    {
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        let ignore_layout = match args.as_slice() {
            [] => false,
            [arg] if arg == "--ignore-page-layout" => true,
            _ => {
                eprintln!("invalid MusicXML worker arguments");
                std::process::exit(1);
            }
        };
        if let Err(error) = ossia_engine::run_musicxml_worker(ignore_layout) {
            eprintln!("MusicXML worker: {}", error.message);
            std::process::exit(1);
        }
        return;
    }
    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "__audio_worker")
    {
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        let result = match args.first().and_then(|arg| arg.to_str()) {
            Some("dettato") => ossia_models::dettato::run(&args[1..]),
            Some("muscriptor") => ossia_models::muscriptor::run(&args[1..]),
            Some("mobimml-piano") => ossia_models::mobimml_piano::run(&args[1..]),
            Some("beat-this") => ossia_models::beat_this::run(&args[1..]),
            Some("duet") => ossia_models::duet::run(&args[1..]),
            Some("scnet") => ossia_models::scnet::run(&args[1..]),
            Some("transkun") => ossia_models::transkun::run(&args[1..]),
            Some("basic-pitch") => ossia_models::basic_pitch::run(&args[1..]),
            Some("rosvot") => ossia_models::rosvot::run(&args[1..]),
            _ => {
                eprintln!("Unknown audio transcription worker");
                std::process::exit(1);
            }
        };
        if let Err(error) = result {
            eprintln!("Audio worker: {error:#}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(feature = "gui")]
    let args = ossia_desktop_lib::desktop_arguments();
    #[cfg(not(feature = "gui"))]
    let args = ossia_backend::cli::arguments();
    if let Ok(home) = ossia_backend::server::resolve_home(args.home.clone()) {
        use ossia_backend::cli::{Command, IntegrateAction};
        // A preview must leave even an unused data directory untouched.
        let role = match args.command.as_ref() {
            Some(Command::Integrate {
                action: IntegrateAction::Install { dry_run: true, .. },
            }) => None,
            Some(Command::Serve) => Some("backend"),
            Some(Command::Mcp) => Some("mcp"),
            Some(_) => Some("cli"),
            None => Some("desktop"),
        };
        if let Some(role) = role {
            ossia_backend::diagnostics::init(&home, role);
        }
    }
    if args.command.is_some() {
        let code = ossia_backend::cli::entry(args).unwrap_or(1);
        ossia_backend::diagnostics::flush();
        std::process::exit(code);
    }
    #[cfg(feature = "gui")]
    ossia_desktop_lib::run(args.config(), !args.no_main_window);
    ossia_backend::diagnostics::flush();
    #[cfg(not(feature = "gui"))]
    {
        eprintln!("GUI feature disabled; use serve, mcp or another CLI command");
        std::process::exit(1);
    }
}
