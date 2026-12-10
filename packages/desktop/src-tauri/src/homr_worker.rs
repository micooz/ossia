//! Isolated local score recognition worker.
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

pub fn run(args: &[OsString]) -> Result<(), String> {
    if args.len() < 6 {
        return Err("invalid homr worker arguments".into());
    }
    let models = Path::new(&args[0]);
    let output = Path::new(&args[1]);
    let job = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or("homr output must have a job directory")?;
    let temp = tempfile::Builder::new()
        .prefix("ossia-homr-")
        .tempdir_in(job)
        .map_err(|e| e.to_string())?;
    let mut pages: Vec<PathBuf> = Vec::new();
    ossia_models::score_progress::report(
        ossia_models::score_progress::ScorePhase::PreparingScorePages,
        None,
    )
    .map_err(|e| e.to_string())?;
    let names: [&str; 3] = [
        args[2].to_str().ok_or("invalid homr model filename")?,
        args[3].to_str().ok_or("invalid homr model filename")?,
        args[4].to_str().ok_or("invalid homr model filename")?,
    ];
    for (index, input) in args[5..].iter().enumerate() {
        let input = Path::new(input);
        if input
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("pdf"))
        {
            let directory = temp.path().join(format!("document-{index}"));
            fs::create_dir(&directory).map_err(|e| e.to_string())?;
            pages.extend(ossia_backend::rasterize_pdf_for_recognition_at_dpi(
                input,
                &directory,
                256usize.saturating_sub(pages.len()),
                300,
            )?);
        } else {
            pages.push(input.to_owned());
        }
        if pages.len() > 256 {
            return Err("invalid homr page count".into());
        }
    }
    ossia_models::homr::recognize_raster_pages_with_model_files(models, names, &pages, output)
        .map_err(|e| format!("{e:#}"))
}
