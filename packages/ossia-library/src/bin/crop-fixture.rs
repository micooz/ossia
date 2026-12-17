use ossia_library::*;
use ossia_score::SvgPage;
use std::{env, fs, path::PathBuf};

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let root = PathBuf::from(args.next().ok_or("missing engine root")?);
    let source_path = args.next().ok_or("missing source")?;
    let output = PathBuf::from(args.next().ok_or("missing output directory")?);
    let start: u32 = args.next().ok_or("missing first measure")?.parse()?;
    let end: u32 = args.next().ok_or("missing last measure")?.parse()?;
    let width: u32 = args.next().ok_or("missing image width")?.parse()?;
    let jianpu = match args.next().as_deref() {
        Some("jianpu") => true,
        Some("staff") => false,
        _ => return Err("expected staff or jianpu notation".into()),
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let source = fs::read_to_string(source_path)?;
    let source = if jianpu {
        format!("% ossia:notation=jianpu\n{source}")
    } else {
        source
    };
    let context = RunContext::default();
    let engine = Engine::verify(&root, &output.join("scratch"), &context)?;
    let library = Library::open(&output.join("library"))?;
    let imported = library.import(
        &engine,
        ImportRequest {
            title: "Crop fixture",
            input: source.as_bytes(),
            format: InputFormat::Ly,
            confirmation: None,
            author: "test",
        },
        &context,
    )?;
    let version_id = imported
        .document
        .ok_or("fixture import did not produce a score")?
        .head_version_id
        .ok_or("fixture has no version")?;
    let mut request = OutputArgs {
        source: OutputSource::Version { version_id },
        format: OutputFormat::Png,
        pages: None,
        width: Some(width),
        pdf_password: None,
        png_quality: None,
        png_transparent: None,
        include_drawing: None,
        output_path: None,
        output_directory: None,
        crop: Some(OutputCrop::Measures {
            range: MeasureRange { start, end },
            staff: None,
        }),
        padding_staff_spaces: Some(2.0),
        expand_repeats: None,
        omit_unpaired_slurs: None,
        audio_range: None,
        wait_ms: None,
    };
    let png = library.crop_output(&engine, &request, &output, "png", &context)?;
    request.format = OutputFormat::Svg;
    request.width = None;
    let svg = library.crop_output(&engine, &request, &output, "svg", &context)?;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec())?;
    let assets = output.join("reference-assets");
    let rendered = engine.compile(&snapshot, &CompileOptions::default(), &assets, &context)?;
    let texts = rendered
        .pages
        .iter()
        .map(|page| fs::read_to_string(assets.join(&page.artifact.path)))
        .collect::<std::io::Result<Vec<_>>>()?;
    let pages = rendered
        .pages
        .iter()
        .zip(&texts)
        .map(|(page, text)| SvgPage {
            page: page.page,
            svg: text,
        })
        .collect::<Vec<_>>();
    let layout = ossia_score::build_layout(&ossia_score::build_index(&source), &pages)?;
    println!(
        "{}",
        serde_json::json!({ "layout": layout, "png": png, "svg": svg })
    );
    Ok(())
}
