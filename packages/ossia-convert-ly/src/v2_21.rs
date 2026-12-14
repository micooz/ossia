// Adapted from LilyPond convertrules.py. See NOTICE for copyright and license.
use super::{duration, Rule};

pub(super) const RULES: &[Rule] = &[
    ([2, 21, 0], |m| {
        duration::markup(m, "note")?;
        duration::tuplet_notes(m)?;
        m.sub(rx!(r#"(\\(?:fret-diagram(?:-terse)?|harp-pedal|justify-string|lookup|musicglyph|postscript|simple|tied-lyric|verbatim-file|with-url|wordwrap-string|discant|freeBass|stdBass|stdBassIV|stdBassV|stdBassVI)\s*)[#$](\\?")"#), "${1}${2}")?;
        m.sub(
            rx!(r"\\partcombine(Force|Up|Down|Chords|Apart|Unisono|SoloI|SoloII|Automatic|)\b"),
            r"\partCombine${1}",
        )?;
        m.sub(rx!(r"\\autochange"), r"\autoChange")?;
        m.sub(rx!(r"\\powerChords"), "")?;
        m.sub(
            rx!(r#""scripts\.trilelement""#),
            r#""scripts.trillelement""#,
        )?;
        m.sub(rx!(r"\\fermataMarkup"), r"\fermata")?;
        m.sub(
            rx!(r"\\(compress|expand)FullBarRests"),
            r"\${1}EmptyMeasures",
        )?;
        if rx!("#(banter|jazz)-chordnames").is_match(m.source.as_ref())? {
            m.warn("Review the removed banter and jazz chord naming functions.");
        }
        Ok(())
    }),
    ([2, 21, 2], |m| {
        m.sub(rx!(r#"\\tocItem\s+""#), r#"\tocItem \markup ""#)?;
        Ok(())
    }),
    ([2, 22, 0], |_| Ok(())),
];
