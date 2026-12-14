// Adapted from LilyPond convertrules.py. See NOTICE for copyright and license.
use super::{duration, legacy, Rule};

pub(super) const RULES: &[Rule] = &[
    ([2, 15, 7], |m| {
        if rx!(r"\\footnote").is_match(m.source.as_ref())? {
            m.warn(r"For non-automatic \footnote commands, set footnote-auto-numbering = ##f in \paper.");
        }
        Ok(())
    }),
    ([2, 15, 9], |m| {
        if m.source.contains("use-breve-rest") {
            m.warn("Review use-breve-rest against round-up-to-longer-rest, round-up-exceptions and usable-duration-logs.");
        }
        Ok(())
    }),
    ([2, 15, 10], |m| {
        m.sub(rx!(r"Stem\s+#'flag-style"), "Flag #'style")?;
        m.sub(rx!(r"Stem\s+#'stroke-style"), "Flag #'stroke-style")?;
        m.sub(rx!(r"Stem\s+#'flag"), "Flag #'stencil")?;
        m.sub(
            rx!(r"(\s+(?:\\once\s*)?)\\override\s+Stem\s+#'transparent\s*=\s*##t"),
            r"${1}\override Stem #'transparent = ##t${1}\override Flag #'transparent = ##t",
        )?;
        m.sub(
            rx!(r"(\s+(?:\\once\s*)?)\\revert\s*Stem\s+#'transparent"),
            r"${1}\revert Stem #'transparent${1}\revert Flag #'transparent",
        )?;
        m.sub(
            rx!(r"(\s+(?:\\once\s*)?)\\override\s+Stem\s+#'stencil\s*=\s*##f"),
            r"${1}\override Stem #'stencil = ##f${1}\override Flag #'stencil = ##f",
        )?;
        m.sub(
            rx!(r"(\s+(?:\\once\s*)?)\\revert\s*Stem\s+#'stencil"),
            r"${1}\revert Stem #'stencil${1}\revert Flag #'stencil",
        )?;
        Ok(())
    }),
    ([2, 15, 16], |m| {
        m.sub(
            rx!(r"(\s+)\\contextStringTuning(\s+)#'([-a-zA-Z]+)(\s+<[^<>]+>)"),
            r"${1}#(define ${3} #{ \stringTuning${4} #})${1}\set stringTunings = #${3}",
        )?;
        m.sub(
            rx!("\n\\\\makeStringTuning(\\s+)#'([-a-zA-Z]+)"),
            "\n\"${2}\" = \\stringTuning",
        )?;
        m.sub(
            rx!(r"\\makeStringTuning(\s+)#'([-a-zA-Z]+)(\s+<[^<>]+>)"),
            r"#(define ${2} #{ \stringTuning${3} #})",
        )?;
        Ok(())
    }),
    ([2, 15, 17], |m| {
        m.sub(
            rx!("\n\\\\markuplines( +)([^ ].*)\n            \\1([^ ])"),
            "\n\\markuplist${1}${2}\n           ${1}${3}",
        )?;
        m.sub(rx!(r"\\markuplines"), r"\markuplist")?;
        m.sub(rx!("@funindex markuplines"), "@funindex markuplist")?;
        if m.source.contains("consistent-broken-slope") {
            m.warn("Use the positions callback to control the slope of broken beams.");
        }
        Ok(())
    }),
    ([2, 15, 18], |m| {
        legacy::exports(m)?;
        Ok(())
    }),
    ([2, 15, 19], |m| {
        m.sub(
            rx!(r"\$\(set-time-signature\s+([0-9]+)\s+([0-9]+)\s*\)"),
            r"\time ${1}/${2}",
        )?;
        m.sub(
            rx!(r"\$\(set-time-signature\s+([0-9]+)\s+([0-9]+)\s+(@paren5@)\)"),
            r"\time #${3} ${1}/${2}",
        )?;
        if rx!(r"\(set-time-signature\s+").is_match(m.source.as_ref())? {
            m.warn(r"Replace remaining set-time-signature calls with \time where possible.");
        }
        Ok(())
    }),
    ([2, 15, 20], |m| {
        m.sub(
            rx!(r"\$\(set-accidental-style\s+'([-a-z]+)\)"),
            r#"\accidentalStyle "${1}""#,
        )?;
        m.sub(
            rx!(r"\$\(set-accidental-style\s+'([-a-z]+)\s+'([-A-Za-z]+)\s*\)"),
            r#"\accidentalStyle #'${2} "${1}""#,
        )?;
        m.sub(
            rx!(r"(@funindex\s+)set-accidental-style"),
            r"${1}\accidentalStyle",
        )?;
        Ok(())
    }),
    ([2, 15, 25], |m| {
        m.sub(
            rx!(r"\\footnote(@arg@)(\s*@markup@)(\s*@markup@)"),
            r"\footnote${2}${1}${3}",
        )?;
        m.sub(
            rx!(r"\\footnoteGrob(@arg@)(@arg@)(\s*@markup@)"),
            r"\footnote${3}${2}${1}",
        )?;
        m.sub(
            rx!(r"\\autoFootnoteGrob(@arg@)(@arg@)"),
            r"\footnote${2}${1}",
        )?;
        m.sub(rx!(r"\\autoFootnote"), r"\footnote")?;
        Ok(())
    }),
    ([2, 15, 32], |m| {
        m.map(rx!(r"\\context\s*@?\{\s*\\Score\s+tempoWholesPerMinute\s*=\s*#\(ly:make-moment\s+([0-9]+)\s+([0-9]+)\)\s*@?\}"), duration::tempo)?;
        Ok(())
    }),
    ([2, 15, 39], |m| {
        legacy::default_footnote(m)?;
        Ok(())
    }),
    ([2, 15, 40], |m| {
        if rx!(r"\bbeamWholeMeasure\b").is_match(m.source.as_ref())? {
            m.warn("Use beamExceptions to configure whole-measure beaming.");
        }
        Ok(())
    }),
    ([2, 15, 42], |m| {
        m.sub(rx!(r"(\\set\s+)stringTuning"), "${1}Staff.stringTuning")?;
        Ok(())
    }),
    ([2, 15, 43], |m| {
        m.sub(
            rx!("\n\"(@word@)\"(\\s*=\\s*\\\\stringTuning)"),
            "\n${1}${2}",
        )?;
        Ok(())
    }),
    ([2, 16, 0], |_| Ok(())),
];
