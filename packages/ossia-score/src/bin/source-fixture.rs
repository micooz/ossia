use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args_os().nth(1).ok_or("missing source fixture")?;
    let source = fs::read_to_string(path)?;
    println!(
        "{}",
        serde_json::to_string(&ossia_score::analyze_source(&source))?
    );
    Ok(())
}
