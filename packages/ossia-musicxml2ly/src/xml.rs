//! A small XML reader: enough of the format to read a MusicXML or an MEI
//! document into a tree shaped like the one Python's ElementTree hands
//! music21.
//!
//! Each element keeps its tag, its attributes, its children, and the text
//! standing before its first child, which is what ElementTree calls `.text`
//! and the only text a MusicXML reader asks for. The prolog, the doctype,
//! comments and processing instructions are passed over.

use crate::error::{Error, FormatErrorKind, Position, Result};

/// One element of a parsed document.
#[derive(Clone, Debug, Default)]
pub(crate) struct Xml {
    pub(crate) tag: String,
    attributes: Vec<(String, String)>,
    /// The text before the first child; `None` where there is none at all.
    text: Option<String>,
    /// The text after this element's end tag, up to its next sibling or its
    /// parent's end: ElementTree's `.tail`.
    tail: Option<String>,
    pub(crate) children: Vec<Xml>,
}

impl Xml {
    /// An attribute's value, where it is set.
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The text before the first child, as written.
    pub(crate) fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The text with the space around it taken off, empty where there is
    /// none: music21's `strippedText`.
    pub(crate) fn stripped(&self) -> &str {
        self.text.as_deref().map_or("", str::trim)
    }

    /// The first child of a tag: ElementTree's `find`.
    pub(crate) fn find(&self, tag: &str) -> Option<&Xml> {
        self.children.iter().find(|child| child.tag == tag)
    }

    /// Every child of a tag, in order: ElementTree's `findall`.
    pub(crate) fn find_all<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a Xml> {
        self.children.iter().filter(move |child| child.tag == tag)
    }

    /// The stripped text of the first child of a tag, empty where the child
    /// or its text is missing.
    pub(crate) fn child_text(&self, tag: &str) -> &str {
        self.find(tag).map_or("", Xml::stripped)
    }

    /// Reads a document and hands back its root element.
    pub(crate) fn parse(document: &str) -> Result<Xml> {
        // A byte order mark says how the text was encoded, and is not part
        // of the document.
        let document = document.strip_prefix(BYTE_ORDER_MARK).unwrap_or(document);

        // A line ends in a line feed whatever the file wrote, as the XML
        // standard has a reader take it.
        let normalized;
        let document = if document.contains('\r') {
            normalized = document.replace("\r\n", "\n").replace('\r', "\n");
            normalized.as_str()
        } else {
            document
        };
        let mut reader = Reader {
            text: document,
            at: 0,
        };
        reader.skip_misc()?;
        let root = reader.element(1)?;
        Ok(root)
    }
}

/// U+FEFF at the start of a decoded document: its byte order mark.
const BYTE_ORDER_MARK: char = '\u{feff}';

/// How deeply elements may nest, the root counted as one: libxml2's
/// default limit. MusicXML and MEI nest a dozen deep; a document nested
/// deeper is refused rather than read by recursion without end.
pub(crate) const MAX_DEPTH: usize = 256;

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    /// The document refused as not well-formed, at the line and column the
    /// reader stands on.
    fn malformed(&self, what: impl std::fmt::Display) -> Error {
        let before = &self.text[..self.at];
        let line = before.matches('\n').count() + 1;
        let column = before
            .rsplit_once('\n')
            .map_or(before, |(_, last)| last)
            .chars()
            .count()
            + 1;
        Error::xml(format!("the document is not well-formed XML: {what}"))
            .of_kind(FormatErrorKind::Malformed)
            .placed(|| Position::line(line).with_column(column))
    }

    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// Skips to just past the next occurrence of `end`.
    fn skip_past(&mut self, end: &str) -> Result<()> {
        match self.rest().find(end) {
            Some(found) => {
                self.at += found + end.len();
                Ok(())
            }
            None => Err(self.malformed(format!("no `{end}` closes what was opened"))),
        }
    }

    /// Skips a doctype, whose internal subset may hold `>` of its own.
    fn skip_doctype(&mut self) -> Result<()> {
        let mut depth = 0usize;
        for (index, character) in self.rest().char_indices() {
            match character {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                '>' if depth == 0 => {
                    self.at += index + 1;
                    return Ok(());
                }
                _ => {}
            }
        }
        Err(self.malformed("the doctype is not closed"))
    }

    /// Skips whitespace, comments, processing instructions and the doctype,
    /// which may stand before and after the root element.
    fn skip_misc(&mut self) -> Result<()> {
        loop {
            self.skip_space();
            let trimmed = self.rest();
            if trimmed.starts_with("<?") {
                self.skip_past("?>")?;
            } else if trimmed.starts_with("<!--") {
                self.skip_past("-->")?;
            } else if trimmed.starts_with("<!DOCTYPE") {
                self.skip_doctype()?;
            } else {
                return Ok(());
            }
        }
    }

    fn name(&mut self) -> Result<String> {
        let rest = self.rest();
        let end = rest
            .find(|character: char| {
                character.is_whitespace() || matches!(character, '>' | '/' | '=')
            })
            .unwrap_or(rest.len());
        if end == 0 {
            return Err(self.malformed("a name was expected"));
        }
        let name = rest[..end].to_string();
        self.at += end;
        Ok(name)
    }

    fn skip_space(&mut self) {
        let remaining = self.rest().trim_start().len();
        self.at = self.text.len() - remaining;
    }

    /// One element, the reader standing on its `<`, nested `depth` deep.
    fn element(&mut self, depth: usize) -> Result<Xml> {
        if depth > MAX_DEPTH {
            return Err(self
                .malformed(format!("elements are nested more than {MAX_DEPTH} deep"))
                .of_kind(FormatErrorKind::TooLarge));
        }
        if !self.rest().starts_with('<') {
            return Err(self.malformed("an element was expected"));
        }
        self.at += 1;
        let mut element = Xml {
            tag: self.name()?,
            ..Xml::default()
        };
        loop {
            self.skip_space();
            let rest = self.rest();
            if rest.starts_with("/>") {
                self.at += 2;
                return Ok(element);
            }
            if rest.starts_with('>') {
                self.at += 1;
                break;
            }
            let name = self.name()?;
            self.skip_space();
            if !self.rest().starts_with('=') {
                return Err(self.malformed(format!("the attribute {name} has no value")));
            }
            self.at += 1;
            self.skip_space();
            let quote = self
                .rest()
                .chars()
                .next()
                .filter(|quote| matches!(quote, '"' | '\''))
                .ok_or_else(|| self.malformed(format!("the attribute {name} is not quoted")))?;
            self.at += 1;
            let end = self
                .rest()
                .find(quote)
                .ok_or_else(|| self.malformed(format!("the attribute {name} is not closed")))?;
            let value = unescape(&self.rest()[..end]);
            self.at += end + 1;
            element.attributes.push((name, value));
        }

        // Content: text, children, comments, until the closing tag.
        // The text before the first child, and then each child's tail.
        let mut text = String::new();
        let close = |element: &mut Xml, text: String| {
            if text.is_empty() {
                return;
            }
            match element.children.last_mut() {
                Some(last) => last.tail = Some(text),
                None => element.text = Some(text),
            }
        };
        loop {
            let rest = self.rest();
            let Some(open) = rest.find('<') else {
                return Err(self.malformed(format!("<{}> is not closed", element.tag)));
            };
            text.push_str(&unescape(&rest[..open]));
            self.at += open;
            let rest = self.rest();
            if rest.starts_with("</") {
                self.skip_past(">")?;
                close(&mut element, text);
                return Ok(element);
            } else if rest.starts_with("<!--") {
                self.skip_past("-->")?;
            } else if rest.starts_with("<![CDATA[") {
                self.at += "<![CDATA[".len();
                let end = self
                    .rest()
                    .find("]]>")
                    .ok_or_else(|| self.malformed("a CDATA section is not closed"))?;
                text.push_str(&self.rest()[..end]);
                self.at += end + 3;
            } else if rest.starts_with("<?") {
                self.skip_past("?>")?;
            } else {
                close(&mut element, std::mem::take(&mut text));
                element.children.push(self.element(depth + 1)?);
            }
        }
    }
}

/// Text with its character and entity references read.
fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find(';') else {
            break;
        };
        let reference = &rest[1..end];
        let read = match reference {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => reference
                .strip_prefix("#x")
                .or_else(|| reference.strip_prefix("#X"))
                .map(|hex| u32::from_str_radix(hex, 16))
                .or_else(|| reference.strip_prefix('#').map(str::parse::<u32>))
                .and_then(|code| code.ok())
                .and_then(char::from_u32),
        };
        match read {
            Some(character) => {
                out.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[path = "../tests/xml.rs"]
mod tests;
