use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    anyhow::ensure!(
        args.len() >= 3,
        "usage: copisteria_profile MODEL_DIR OUTPUT.xml PAGE... "
    );
    let start = std::time::Instant::now();
    ossia_models::copisteria::recognize_raster_pages(&args[0], &args[2..], &args[1])?;
    eprintln!(
        "copisteria-profile\ttotal\t{:.3}",
        start.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
