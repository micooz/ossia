//! Run native homr outside the desktop worker for reference comparisons.
use std::{env, path::PathBuf};

fn main() -> anyhow::Result<()> {
    let mut args = env::args_os().skip(1);
    let models = PathBuf::from(
        args.next()
            .ok_or_else(|| anyhow::anyhow!("missing model directory"))?,
    );
    let output = PathBuf::from(
        args.next()
            .ok_or_else(|| anyhow::anyhow!("missing output"))?,
    );
    let pages: Vec<_> = args.map(PathBuf::from).collect();
    ossia_models::homr::recognize_raster_pages(&models, &pages, &output)
}
