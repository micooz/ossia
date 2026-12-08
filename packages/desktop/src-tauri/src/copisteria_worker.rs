//! Isolated local score recognition worker.
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

pub fn run(args: &[OsString]) -> Result<(), String> {
    if args.len() < 3 {
        return Err("invalid Copisteria worker arguments".into());
    }
    let models = Path::new(&args[0]);
    let output = Path::new(&args[1]);
    let job = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or("Copisteria output must have a job directory")?;
    let temp = tempfile::Builder::new()
        .prefix("ossia-copisteria-")
        .tempdir_in(job)
        .map_err(|e| e.to_string())?;
    let mut pages: Vec<PathBuf> = Vec::new();
    ossia_models::score_progress::report(
        ossia_models::score_progress::ScorePhase::PreparingScorePages,
        None,
    )
    .map_err(|e| e.to_string())?;
    for (index, input) in args[2..].iter().enumerate() {
        let input = Path::new(input);
        if input
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("pdf"))
        {
            let directory = temp.path().join(format!("document-{index}"));
            fs::create_dir(&directory).map_err(|e| e.to_string())?;
            pages.extend(ossia_backend::rasterize_pdf_for_recognition(
                input,
                &directory,
                256usize.saturating_sub(pages.len()),
            )?);
        } else {
            pages.push(input.to_owned());
        }
        if pages.len() > 256 {
            return Err("invalid Copisteria page count".into());
        }
    }
    ossia_models::copisteria::recognize_raster_pages(models, &pages, output)
        .map_err(|e| format!("{e:#}"))
}
