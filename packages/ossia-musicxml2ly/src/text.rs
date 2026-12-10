//! Text in scores: music21's `text` module. The lyrics of a stream joined
//! into words and lines, the articles of a title moved to its front or its
//! end, and the [`TextBox`] a page carries.
//!
//! ```
//! use music21::text::{assemble_lyrics, prepend_article};
//! use music21::tinynotation::from_tiny_notation;
//!
//! let mut line = from_tiny_notation("4/4 c4_Hi d4_there")?;
//! assert_eq!(assemble_lyrics(&line, 1, " "), "Hi there");
//! assert_eq!(prepend_article("Ale is Dear, The", None)?, "The Ale is Dear");
//! # Ok::<(), music21::Error>(())
//! ```

use crate::{
    defaults::IntegerType,
    error::{Error, Result},
    notation::Lyric,
};

/// The articles of each language music21 knows, by its language code:
/// music21's `articleReference`.
pub const ARTICLES: [(&str, &[&str]); 8] = [
    ("ar", &["al-"]),
    ("en", &["the", "a", "an"]),
    (
        "de",
        &[
            "der", "die", "das", "des", "dem", "den", "ein", "eine", "einer", "einem", "einen",
        ],
    ),
    ("nl", &["de", "het", "'t", "een"]),
    (
        "es",
        &["el", "la", "los", "las", "un", "una", "unos", "unas"],
    ),
    ("pt", &["o", "a", "os", "as", "um", "uma", "uns", "umas"]),
    (
        "fr",
        &[
            "le", "la", "les", "l'", "un", "une", "des", "du", "de la", "des",
        ],
    ),
    (
        "it",
        &[
            "il", "lo", "la", "l'", "i", "gli", "le", "un'", "un", "uno", "una", "del", "dello",
            "della", "dei", "degli", "delle",
        ],
    ),
];

/// The articles of a language, or of every language for none.
fn articles(language: Option<&str>) -> Result<Vec<&'static str>> {
    match language {
        None => Ok(ARTICLES
            .iter()
            .flat_map(|(_, articles)| articles.iter().copied())
            .collect()),
        Some(code) => ARTICLES
            .iter()
            .find(|(known, _)| *known == code)
            .map(|(_, articles)| articles.to_vec())
            .ok_or_else(|| Error::Text(format!("no articles known for language {code:?}"))),
    }
}

/// A title with an article written after a comma at its end put back in
/// front, `The Ale is Dear` for `Ale is Dear, The`: music21's
/// `prependArticle`. `language` is a code from [`ARTICLES`]; with none,
/// every language's articles are looked for. Text with no such article is
/// handed back as it is.
///
/// # Errors
///
/// A language [`ARTICLES`] has no articles for.
pub fn prepend_article(text: &str, language: Option<&str>) -> Result<String> {
    if !text.contains(',') {
        return Ok(text.to_string());
    }
    let articles = articles(language)?;
    let Some((before, trailing)) = text.rsplit_once(',') else {
        return Ok(text.to_string());
    };
    let trailing = trailing.trim();
    if articles.contains(&trailing.to_lowercase().as_str()) {
        Ok(format!("{trailing} {before}"))
    } else {
        Ok(text.to_string())
    }
}

/// Text standing anywhere on a page, its title or a header: music21's
/// `TextBox`, MusicXML's `<credit>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextBox {
    /// The text, its lines joined by newlines: `content`.
    pub content: String,
    /// The page it stands on, the first where nothing says: `page`.
    pub page: i64,
    /// Where it stands and how it is drawn: `style`.
    pub style: crate::style::TextStyle,
}

impl TextBox {
    /// A text box on the first page, centred across and hung from the top
    /// at 500 tenths each way, as music21's `TextBox(content)` starts.
    pub fn new(content: impl Into<String>) -> Self {
        let mut style = crate::style::TextStyle::default();
        style.absolute_x = Some(crate::style::StyleValue::Whole(500));
        style.absolute_y = Some(crate::style::StyleValue::Whole(500));
        style
            .set_align_vertical(Some("top"))
            .expect("top is an alignment");
        style
            .set_align_horizontal(Some("center"))
            .expect("center is an alignment");
        Self {
            content: content.into(),
            page: 1,
            style,
        }
    }
}
