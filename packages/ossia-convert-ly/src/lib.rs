//! In-memory LilyPond syntax migration. See NOTICE for the upstream rules.
use fancy_regex::Regex;
use std::borrow::Cow;

macro_rules! rx {
    ($pattern:expr) => {{
        static RE: std::sync::LazyLock<fancy_regex::Regex> =
            std::sync::LazyLock::new(|| $crate::patterns::compile($pattern));
        &*RE
    }};
}

mod duration;
mod fonts;
mod legacy;
mod patterns;
mod v2_15;
mod v2_17;
mod v2_19;
mod v2_21;
mod v2_23;
mod v2_25;
mod v2_27;
mod version;

pub use version::declared_version;

/// Earliest syntax supported by the rule set.
pub const MIN_VERSION: [u32; 3] = [2, 14, 0];

/// Newest syntax supported by the rule set.
pub const TARGET: &str = "2.27.6";

/// A migration result. A stopped migration contains only the last successful
/// revision, for diagnosis. It must never be imported as a successful result.
#[derive(Debug)]
pub struct Migration {
    /// Candidate in UTF-8 with LF line endings, including on a stopped migration.
    pub source: String,
    /// Declared version of this candidate, including the last completed step on failure.
    pub version: String,
    /// Manual checks required for syntax whose meaning may have changed.
    pub warnings: Vec<String>,
    /// The first failed rule and the reason it could not finish.
    pub failure: Option<String>,
}

type Captures<'a> = fancy_regex::Captures<'a, str>;
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
// Keep the previous version intact until the whole rule succeeds.
struct Step<'a> {
    source: Cow<'a, str>,
    warnings: Vec<String>,
}
type Rule = ([u32; 3], fn(&mut Step) -> Result);
const RULES: &[&[Rule]] = &[
    v2_15::RULES,
    v2_17::RULES,
    v2_19::RULES,
    v2_21::RULES,
    v2_23::RULES,
    v2_25::RULES,
    v2_27::RULES,
];

/// Migrate UTF-8 source to the bundled LilyPond syntax.
pub fn migrate(source: &str) -> std::result::Result<Migration, String> {
    migrate_with_cancel(source, || false)
}

/// Check cancellation between version steps. Invalid declarations and
/// unsupported versions are rejected before applying any rules.
pub fn migrate_with_cancel(
    source: &str,
    mut cancelled: impl FnMut() -> bool,
) -> std::result::Result<Migration, String> {
    if cancelled() {
        return Err("LilyPond migration cancelled".into());
    }
    let text = if source.contains('\r') {
        source.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        source.to_owned()
    };
    let (from, value) = declared_version(&text)?;
    let latest = RULES.iter().copied().flatten().next_back().unwrap().0;
    if !(MIN_VERSION..=latest).contains(&from) {
        return Err(format!(
            "Cannot migrate LilyPond {value}. Supported versions are 2.14.0 through {TARGET}."
        ));
    }
    let mut m = Migration {
        source: text,
        version: value,
        warnings: Vec::new(),
        failure: None,
    };
    for &([major, minor, patch], apply) in RULES.iter().copied().flatten() {
        if [major, minor, patch] <= from {
            continue;
        }
        if cancelled() {
            return Err("LilyPond migration cancelled".into());
        }
        let number = format!("{major}.{minor}.{patch}");
        let mut step = Step {
            source: Cow::Borrowed(&m.source),
            warnings: Vec::new(),
        };
        if let Err(error) = apply(&mut step) {
            m.failure = Some(format!("Migration stopped at {number}: {error}"));
            break;
        }
        m.warnings.extend(
            step.warnings
                .into_iter()
                .map(|warning| format!("LilyPond {number}: {warning}")),
        );
        if let Cow::Owned(next) = step.source {
            m.source = next;
        }
        m.version = number;
    }
    version::update(&mut m.source, &m.version)?;
    Ok(m)
}

impl Step<'_> {
    fn warn(&mut self, message: &str) {
        self.warnings.push(message.to_owned());
    }

    fn literal(&mut self, from: &str, to: &str) {
        if self.source.contains(from) {
            self.source = Cow::Owned(self.source.replace(from, to));
        }
    }

    fn sub(&mut self, pattern: &Regex, replacement: &str) -> Result {
        if let Cow::Owned(s) = pattern.try_replacen(&self.source, 0, replacement)? {
            self.source = Cow::Owned(s);
        }
        Ok(())
    }

    fn map(&mut self, pattern: &Regex, f: impl FnMut(&Captures) -> Result<String>) -> Result {
        if let Cow::Owned(s) = rewrite(&self.source, pattern, f)? {
            self.source = Cow::Owned(s);
        }
        Ok(())
    }
}

// Fallible callbacks must propagate numeric and regex errors rather than
// silently leaving a partially rewritten expression in a successful score.
fn rewrite<'a>(
    source: &'a str,
    pattern: &Regex,
    mut f: impl FnMut(&Captures) -> Result<String>,
) -> Result<Cow<'a, str>> {
    let mut out = String::new();
    let mut pos = 0;
    for cap in pattern.captures_iter(source) {
        let cap = cap?;
        let hit = cap.get(0).unwrap();
        out.push_str(&source[pos..hit.start()]);
        out.push_str(&f(&cap)?);
        pos = hit.end();
    }
    if pos == 0 {
        return Ok(Cow::Borrowed(source));
    }
    out.push_str(&source[pos..]);
    Ok(Cow::Owned(out))
}

fn overrides(m: &mut Step) -> Result {
    m.map(
        rx!(r"(\\(?:override|revert)\s+)(@grob@\s+@path@)"),
        legacy::path,
    )
}

#[cfg(test)]
#[path = "../tests/rules/mod.rs"]
mod tests;
