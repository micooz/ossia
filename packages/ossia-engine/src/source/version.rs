use ossia_convert_ly::declared_version;

fn parse_version(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.split('.');
    let version = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(version)
}

/// Check explicit top-level LilyPond version declarations in imported files.
pub(crate) fn check_version(
    source: &str,
    engine_version: &str,
) -> Result<([u32; 3], String), String> {
    let (version, value) = declared_version(source)?;
    if version < ossia_convert_ly::MIN_VERSION {
        return Err(format!(
            "LilyPond {value} is older than the minimum supported version 2.14.0."
        ));
    }
    let engine = parse_version(engine_version)
        .ok_or_else(|| format!("Cannot determine bundled LilyPond version: {engine_version}"))?;
    if version > engine {
        return Err(format!(
            "LilyPond {value} is newer than the bundled engine {engine_version}."
        ));
    }
    Ok((version, value))
}

#[cfg(test)]
#[path = "../../tests/source/version.rs"]
mod tests;
