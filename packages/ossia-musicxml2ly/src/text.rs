//! Score titles and positioned MusicXML credits.

/// Articles recognized in title suffixes across supported languages.
const ARTICLES: &[&str] = &[
    "al-", "the", "a", "an", "der", "die", "das", "des", "dem", "den", "ein", "eine", "einer",
    "einem", "einen", "de", "het", "'t", "een", "el", "la", "los", "las", "un", "una", "unos",
    "unas", "o", "os", "as", "um", "uma", "uns", "umas", "le", "les", "l'", "une", "du", "de la",
    "il", "lo", "i", "gli", "un'", "uno", "del", "dello", "della", "dei", "degli", "delle",
];

/// Move a trailing article to the front while preserving its capitalization.
pub fn prepend_article(text: &str) -> String {
    if let Some((before, trailing)) = text.rsplit_once(',') {
        let article = trailing.trim();
        if ARTICLES.contains(&article.to_lowercase().as_str()) {
            return format!("{article} {before}");
        }
    }
    text.to_string()
}

/// Text standing anywhere on a page, its title or a header: music21's
/// `TextBox`, MusicXML's `<credit>`.
#[derive(Clone, Debug, PartialEq)]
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

#[cfg(test)]
#[path = "../tests/text.rs"]
mod tests;
