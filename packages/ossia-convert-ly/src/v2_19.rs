// Adapted from LilyPond convertrules.py. See NOTICE for copyright and license.
use super::{legacy, Rule};

pub(super) const RULES: &[Rule] = &[
    ([2, 19, 2], |m| {
        m.sub(rx!(r#"(\\lyricsto\s*(?:#?"[^"]*"|\b@word@\b)\s*)(\\(?:new|context)\s*(?:#?"[^"]*"|\b@word@\b)(?:\s*=\s*(?:#?"[^"]*"|\b@word@\b))?\s*)"#), "${2}${1}")?;
        m.sub(
            rx!(r#"(\\lyricsto\s*(?:#?"[^"]*"|\b@word@\b)\s*)\\lyricmode\b\s*"#),
            "${1}",
        )?;
        m.sub(
            rx!(r#"(\\lyricsto\s*(?:#?"[^"]*"|\b@word@\b)\s*)\\lyrics\b\s*"#),
            r"\new Lyrics ${1}",
        )?;
        m.sub(rx!(r"\\lyricmode\s*(\\lyricsto\b)"), "${1}")?;
        Ok(())
    }),
    ([2, 19, 7], |m| {
        m.sub(rx!(r"\bkeySignature\b"), "keyAlterations")?;
        m.sub(rx!(r"\blastKeySignature\b"), "lastKeyAlterations")?;
        m.sub(rx!(r"\blocalKeySignature\b"), "localAlterations")?;
        Ok(())
    }),
    ([2, 19, 11], |m| {
        m.sub(rx!(r"\bthin-kern\b"), "segno-kern")?;
        Ok(())
    }),
    ([2, 19, 16], |m| {
        m.sub(
            rx!(r"\bimplicitTimeSignatureVisibility\b"),
            "initialTimeSignatureVisibility",
        )?;
        m.sub(
            rx!("(@before_id@[a-g])((?:sharp){1,2}|(?:flat){1,2})@after_id@"),
            "${1}-${2}",
        )?;
        m.sub(
            rx!(r"\\override(\s+)([a-zA-Z]+\.)?TimeSignature.style(\s*)=(\s*)\#'\(\)"),
            r"\override${1}${2}TimeSignature.style${3}=${4}#'numbered",
        )?;
        m.sub(
            rx!(r"\\tweak(\s+)(TimeSignature\.)?style(\s*)\#'\(\)(\s+)\\time"),
            r"\tweak${1}${2}style${3}#'numbered${4}\time",
        )?;
        Ok(())
    }),
    ([2, 19, 22], |m| {
        m.sub(rx!(r"\\whiteout(?![a-z_-])"), r"\whiteout-box")?;
        m.sub(rx!(r"\b\.whiteout(?![a-z_-])\b"), ".whiteout-box")?;
        m.sub(rx!(r"#'whiteout(?![a-z_-])\b"), "#'whiteout-box")?;
        m.sub(rx!(r"\bstencil-whiteout\b"), "stencil-whiteout-box")?;
        legacy::parser_arguments(m)?;
        m.sub(rx!(r"(\(\s*\(ly:music-function-extract\s+@word@\s*\)\s+)\(\*parser\*\)\s*\(\*location\*\)"), "${1}")?;
        m.literal("ChordNameVoice", "ChordNames");
        Ok(())
    }),
    ([2, 19, 24], |m| {
        m.sub(
            rx!(r#"(?<=\s|["\\()])music-has-type(?=\s|["\\()])"#),
            "music-is-of-type?",
        )?;
        m.sub(rx!(r"(\\applyOutput\s+)#'([a-zA-Z])"), "${1}${2}")?;
        Ok(())
    }),
    ([2, 19, 28], |m| {
        m.sub(rx!(":5([.^][1-9])"), ":3.5${1}")?;
        m.sub(rx!(r":3\.5((?:\.[0-9]+)*\^(?:[0-9]+\.)*)3\."), ":5${1}")?;
        m.sub(
            rx!(r":3\.5((?:\.[0-9]+)*\^?:[0-9]+(?:\.[0-9]+)*)\.3(?![.0-9])"),
            ":5${1}",
        )?;
        m.sub(rx!(r":3\.5((?:\.[0-9]+)*)\^3(?=\s|\})"), ":5${1}")?;
        m.sub(rx!(r":sus(?=\s|\})"), ":5")?;
        m.sub(rx!(r":1\.5(?=\s|[.^}])"), ":5")?;
        Ok(())
    }),
    ([2, 19, 29], |m| {
        m.sub(
            rx!(r"(\\partcombine(?:Apart|Chords|Unisono|SoloII?|Automatic))Once\b"),
            r"\once ${1}",
        )?;
        m.sub(rx!(r"(\\partcombineForce@arg@)\s*##f(\s)"), "${1}${2}")?;
        m.sub(
            rx!(r"(\\partcombineForce@arg@)\s*##t(\s)"),
            r"\once ${1}${2}",
        )?;
        Ok(())
    }),
    ([2, 19, 32], |m| {
        m.sub(rx!(r"\\whiteout-box(?![a-z_-])"), r"\whiteout")?;
        m.sub(rx!(r"\b\.whiteout-box(?![a-z_-])\b"), ".whiteout")?;
        m.sub(rx!(r"#'whiteout-box(?![a-z_-])\b"), "#'whiteout")?;
        Ok(())
    }),
    ([2, 19, 39], |m| {
        m.map(rx!(r"(\s)((?:markup-markup-spacing|markup-system-spacing|score-markup-spacing|last-bottom-spacing|score-system-spacing|system-system-spacing|top-markup-spacing|top-system-spacing)(?:\s+#\s*'\s*@word@)+)(?=\s*=)"), legacy::path)?;
        Ok(())
    }),
    ([2, 19, 40], |m| {
        legacy::beats(m)?;
        Ok(())
    }),
    ([2, 19, 46], |m| {
        legacy::modifications(m)?;
        Ok(())
    }),
    ([2, 19, 49], |m| {
        let computed =
            rx!(r"(\\(?:tweak|override|overrideProperty)\s+@id_path@)id(\s*=?\s*(?:\\|#\s*\())");
        if computed.is_match(m.source.as_ref())? {
            m.warn("Supply an association list for computed output-attributes values.");
            m.sub(computed, "${1}output-attributes${2}")?;
        }
        m.sub(
            rx!(r"(\\(?:tweak|override|overrideProperty|revert)\s+@id_path@)id"),
            "${1}output-attributes.id",
        )?;
        Ok(())
    }),
    ([2, 20, 0], |m| {
        legacy::german(m)?;
        Ok(())
    }),
];
