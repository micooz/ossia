use crate::{invalid, storage, Result};
use std::path::Path;

pub(crate) fn read_input_file(path: &str, operation: &str) -> Result<Vec<u8>> {
    let path = Path::new(path);
    if !path.is_absolute() {
        return Err(invalid(format!("{operation} path must be absolute")));
    }
    let input_error = |error| storage(format!("{operation} input {}: {error}", path.display()));
    let metadata = std::fs::metadata(path).map_err(input_error)?;
    if !metadata.is_file() || metadata.len() > 128 * 1024 * 1024 {
        return Err(invalid(format!(
            "{operation} requires a file of at most 128 MiB"
        )));
    }
    let mut bytes = Vec::new();
    use std::io::Read;
    std::fs::File::open(path)
        .map_err(input_error)?
        .take(128 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(input_error)?;
    if bytes.len() > 128 * 1024 * 1024 {
        return Err(invalid(format!("{operation} exceeds 128 MiB")));
    }
    Ok(bytes)
}
