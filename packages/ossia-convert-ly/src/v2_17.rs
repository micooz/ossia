// Adapted from LilyPond convertrules.py. See NOTICE for copyright and license.
use super::{duration, legacy, overrides, Rule};

pub(super) const RULES: &[Rule] = &[
    ([2, 17, 0], |m| {
        m.literal("blank-page-force", "blank-page-penalty");
        m.literal("blank-last-page-force", "blank-last-page-penalty");
        m.literal(
            "blank-after-score-page-force",
            "blank-after-score-page-penalty",
        );
        Ok(())
    }),
    ([2, 17, 4], |m| {
        m.sub(
            rx!(r"\\shape(\s+(?:[a-zA-Z]+|@string@))(@arg@)"),
            r"\shape${2}${1}",
        )?;
        Ok(())
    }),
    ([2, 17, 5], |m| {
        m.map(rx!(r#"@bar@"([^"\\\s]*)""#), |c| {
            let glyph = match &c[3] {
                "|:" => ".|:",
                ":|" => ":|.",
                "||:" => ".|:-||",
                ":|:" => ":..:",
                ".|." => "..",
                "|S" => "S-|",
                "S|" => "S-S",
                ":|S" => ":|.S",
                ":|S." => ":|.S-S",
                "S|:" => "S.|:-S",
                ".S|:" => "S.|:",
                ":|S|:" => ":|.S.|:",
                ":|S.|:" => ":|.S.|:-S",
                ":" => ";",
                "|s" => "|-s",
                "dashed" => "!",
                "kievan" => "k",
                "empty" => "-",
                _ => return Ok(c[0].into()),
            };
            Ok(format!(r#"{}{}"{glyph}""#, &c[1], &c[2]))
        })
    }),
    ([2, 17, 6], |m| {
        m.sub(rx!(r#"(\\accidentalStyle\s+)#?"([-A-Za-z]+)""#), "${1}${2}")?;
        m.sub(
            rx!(r#"(\\accidentalStyle\s+)#'([A-Za-z]+)\s+#?"?([-A-Za-z]+)"?"#),
            "${1}${2}.${3}",
        )?;
        m.sub(
            rx!(r#"(\\(?:alterBroken|overrideProperty)\s+)#?"([A-Za-z]+)\s*\.\s*([A-Za-z]+)""#),
            "${1}${2}.${3}",
        )?;
        m.sub(
            rx!(r#"(\\tweak\s+)#?"?([A-W][A-Za-z]*)"?\s+?#'([a-zX-Z][-A-Za-z]*)"#),
            "${1}${2}.${3}",
        )?;
        m.sub(rx!(r"(\\tweak\s+)#'([a-zX-Z][-A-Za-z]*)"), "${1}${2}")?;
        legacy::footnotes(m)?;
        m.sub(
            rx!(r"(\\alterBroken)(\s+[A-Za-z.]+)(@arg@@arg@)"),
            "${1}${3}${2}",
        )?;
        m.map(
            rx!(r"(\\overrideProperty\s+)(@grob@\s+@path@)"),
            legacy::path,
        )?;
        overrides(m)?;
        Ok(())
    }),
    ([2, 17, 11], |m| {
        m.map(
            rx!(
                r"\\set\s+tupletSpannerDuration\s*=\s*#\(ly:make-moment\s+([0-9]+)\s+([0-9]+)\s*\)"
            ),
            duration::tuplet_span,
        )?;
        m.sub(
            rx!(r"\\unset tupletSpannerDuration"),
            r"\tupletSpan \default",
        )?;
        m.sub(
            rx!(r"\\times(\s*)([0-9]+)/([0-9]+)"),
            r"\tuplet${1}${3}/${2}",
        )?;
        m.sub(
            rx!(r"(\(ly:make-moment\s+-?[0-9]+)\s+([1-9][0-9]*\))"),
            "${1}/${2}",
        )?;
        m.sub(
            rx!(r"(\(ly:make-moment\s+-?[0-9]+)\s+([0-9]+\s+-?[0-9]+)\s([0-9]+\))"),
            "${1}/${2}/${3}",
        )?;
        m.sub(
            rx!(r"(\(ly:make-duration\s+-?[0-9]+\s+[0-9]+\s+[0-9]+)\s+([0-9]+\))"),
            "${1}/${2}",
        )?;
        Ok(())
    }),
    ([2, 17, 14], |m| {
        m.map(rx!(r"\\context\s*@?\{(@brace20@)\}"), legacy::accepts)?;
        Ok(())
    }),
    ([2, 17, 15], |m| {
        legacy::relative(m)?;
        Ok(())
    }),
    ([2, 17, 18], |m| {
        m.literal("OctavateEight", "ClefModifier");
        m.literal("octavate-eight-interface", "clef-modifier-interface");
        m.literal("clefOctavation", "clefTransposition");
        m.literal("clefOctavationFormatter", "clefTranspositionFormatter");
        m.literal("clefOctavationStyle", "clefTranspositionStyle");
        m.literal("cueClefOctavation", "cueClefTransposition");
        m.literal(
            "cueClefOctavationFormatter",
            "cueClefTranspositionFormatter",
        );
        m.literal("cueClefOctavationStyle", "cueClefTranspositionStyle");
        Ok(())
    }),
    ([2, 17, 19], |m| {
        m.map(
            rx!(r"\\(?:left-|right-|center-|)column\s*\{@brace20@\}"),
            legacy::vspace,
        )?;
        Ok(())
    }),
    ([2, 17, 20], |m| {
        m.sub(rx!(r"(((?:\\once\s*)?)\\override\s+((?:\w+\.)?)Stem\.(transparent|color)\s*=\s*(#\S+))\s+\2\\override\s+\3Flag\.\4\s*=\s*\5"), "${1}")?;
        m.sub(rx!(r"(((?:\\once\s*)?)\\revert\s+((?:\w+\.)?)Stem\.(transparent|color))\s+\2\\revert\s+\3Flag\.\4"), "${1}")?;
        m.sub(rx!(r"(\\tweak\s+((?:\w+\.)?)Stem\.(transparent|color)\s+(#\S+))\s+\\tweak\s+\2Flag\.\3\s+\4"), "${1}")?;
        Ok(())
    }),
    ([2, 17, 25], |m| {
        legacy::symbols(m)?;
        Ok(())
    }),
    ([2, 17, 27], |m| {
        m.sub(
            rx!(r"\\stringTuning\s*\\notemode(\s*)@?\{\s*(.*?)\s*@?\}"),
            r"\stringTuning${1}${2}",
        )?;
        if rx!(r"[^-\w]staff-padding[^-\w]").is_match(m.source.as_ref())? {
            m.warn("Check staff-padding distances. They are measured to the baseline.");
        }
        Ok(())
    }),
    ([2, 17, 29], |m| {
        m.sub(
            rx!("(\r?\n?[ \t]*\\\\(?:consists|remove)\\s*)(\"?)Dynamic_engraver\\2"),
            "${1}${2}New_dynamic_engraver${2}${1}${2}Dynamic_align_engraver${2}",
        )?;
        m.literal("New_dynamic_engraver", "Dynamic_engraver");
        Ok(())
    }),
    ([2, 17, 97], |m| {
        m.sub(rx!(r"(\(make-relative\s+\(\s*(([A-Za-z][-_A-Za-z0-9]*)(?:\s+[A-Za-z][-_A-Za-z0-9]*)*)\s*\)\s*)\3(?=\s)"), "${1}(make-event-chord (list ${2}))")?;
        m.sub(rx!(r"(\(make-relative\s+\(\s*([A-Za-z][-_A-Za-z0-9]*(?:\s+([A-Za-z][-_A-Za-z0-9]*))+)\s*\)\s*)\3(?=\s)"), "${1}(make-sequential-music (list ${2}))")?;
        Ok(())
    }),
    ([2, 18, 0], |_| Ok(())),
];
