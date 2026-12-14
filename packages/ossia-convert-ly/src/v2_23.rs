// Adapted from LilyPond convertrules.py. See NOTICE for copyright and license.
use super::{duration, overrides, Rule};

pub(super) const RULES: &[Rule] = &[
    ([2, 23, 1], |m| {
        m.sub(
            rx!(r#""noteheads\.[ud](1|2)(triangle|(?:do|re|ti)(?:Thin)?)""#),
            r#""noteheads.s${1}${2}""#,
        )?;
        m.sub(rx!(r#"\\bar(\s+)"S""#), r#"\bar${1}"S-||""#)?;
        m.sub(rx!(r#"\\bar(\s+)"S-\|""#), r#"\bar${1}"S""#)?;
        m.sub(rx!(r#"segnoType(\s+=\s+)#?"S""#), r#"segnoType${1}"S-||""#)?;
        m.sub(rx!(r#"segnoType(\s+=\s+)#?"S-\|""#), r#"segnoType${1}"S""#)?;
        duration::markup(m, "rest")?;
        if m.source.contains("#'(multi-measure-rest . #t)") && m.source.contains(r"\rest-by-number")
        {
            m.warn(r"Use \multi-measure-rest-by-number with the number of measures.");
        }
        Ok(())
    }),
    ([2, 23, 2], |m| {
        m.sub(rx!(r#"(\\consists\s+"?Melody_engraver"?)\s+\\override\s+Stem\.neutral-direction\s+=\s+#'\(\)"#), "${1}")?;
        if rx!(r"Stem\.neutral-direction").is_match(m.source.as_ref())?
            && m.source.contains("Melody_engraver")
        {
            m.warn("Check whether suspendMelodyDecisions should replace Stem.neutral-direction overrides.");
        }
        m.sub(
            rx!(r"\(scm (accreg|display-lily|graphviz|guile-debugger|song|to-xml)\)"),
            "(lily ${1})",
        )?;
        Ok(())
    }),
    ([2, 23, 3], |m| {
        m.sub(rx!("(?<!-)glyph-name-alist"), "alteration-glyph-name-alist")?;
        if m.source.contains("ly:round-filled-polygon") {
            m.warn("Review ly:round-polygon arguments and the new default extroversion.");
        }
        Ok(())
    }),
    ([2, 23, 4], |m| {
        m.literal("ly:context-now", "ly:context-current-moment");
        m.sub(
            rx!("(ControlPoint|ControlPolygon|Footnote|BalloonText)(Item|Spanner)"),
            "${1}",
        )?;
        m.literal("ParenthesesItem", "Parentheses");
        m.literal("parentheses-item::", "parentheses-interface::");
        m.sub(rx!(r"TrillPitchGroup\.(font|color|extra-offset|layer|output-attributes|rotation|stencil|stencils|transparent|whiteout)"), "TrillPitchParentheses.${1}")?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]print-page-number-check-first"),
            r"\if \should-print-page-number",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]create-page-number-stencil"),
            r"\if \should-print-page-numbers-global",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]print-all-headers"),
            r"\if \should-print-all-headers",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]first-page"),
            r"\if \on-first-page",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]not-first-page"),
            r"\unless \on-first-page",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[#$]\(on-page (\d+)\)"),
            r"\if \on-page #${1}",
        )?;
        m.sub(rx!(r"\\on-the-fly\s+[\\#$]last-page"), r"\if \on-last-page")?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]part-first-page"),
            r"\if \on-first-page-of-part",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]not-part-first-page"),
            r"\unless \on-first-page-of-part",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]part-last-page"),
            r"\if \on-last-page-of-part",
        )?;
        m.sub(
            rx!(r"\\on-the-fly\s+[\\#$]not-single-page"),
            r"\unless \single-page",
        )?;
        Ok(())
    }),
    ([2, 23, 5], |m| {
        if rx!(r#"\\consists\s+"?Mark_engraver"?"#).is_match(m.source.as_ref())? {
            m.warn("Use separate Mark_tracking_translators for independent mark sequences.");
        }
        Ok(())
    }),
    ([2, 23, 6], |m| {
        m.literal("defaultBarType", "measureBarType");
        m.literal("doubleRepeatSegnoType", "doubleRepeatSegnoBarType");
        m.literal("doubleRepeatType", "doubleRepeatBarType");
        m.literal("endRepeatSegnoType", "endRepeatSegnoBarType");
        m.literal("endRepeatType", "endRepeatBarType");
        m.literal("fineSegnoType", "fineSegnoBarType");
        m.literal("fineStartRepeatSegnoType", "fineStartRepeatSegnoBarType");
        m.literal("markFormatter", "rehearsalMarkFormatter");
        m.literal("segnoType", "segnoBarType");
        m.literal("startRepeatSegnoType", "startRepeatSegnoBarType");
        m.literal("startRepeatType", "startRepeatBarType");
        m.literal("underlyingRepeatType", "underlyingRepeatBarType");
        m.sub(
            rx!(r#"((make-articulation|'articulation-type)\s+)"(\w+)""#),
            "${1}'${3}",
        )?;
        m.sub(
            rx!(r#"(dash(Hat|Plus|Dash|Bang|Larger|Dot|Underscore)\s+)=(\s+)"(\w+)""#),
            "${1}=${3}#(make-articulation '${4})",
        )?;
        if rx!(r"(?!(?<=\()markup->string\s+\w+\))markup->string").is_match(m.source.as_ref())? {
            m.warn("Review optional arguments to markup->string.");
        }
        m.literal(
            "ly:grob-spanned-rank-interval",
            "ly:grob-spanned-column-rank-interval",
        );
        Ok(())
    }),
    ([2, 23, 7], |m| {
        if m.source.contains("all-bar-numbers-visible")
            && m.source.contains("BarNumber.break-visibility")
            && !m.source.contains(r#"\bar """#)
        {
            m.warn("Check the initial bar number when using all-bar-numbers-visible.");
        }
        Ok(())
    }),
    ([2, 23, 8], |m| {
        m.sub(rx!(r"scripts\.augmentum"), "dots.dotvaticana")?;
        m.sub(rx!(r"scripts\.trillelement"), "scripts.trill_element")?;
        m.literal(
            "ly:skyline::get-touching-point",
            "ly:skyline-touching-point",
        );
        m.literal("ly:skyline::get-distance", "ly:skyline-distance");
        m.literal("ly:skyline::get-max-height", "ly:skyline-max-height");
        m.literal(
            "ly:skyline::get-max-height-position",
            "ly:skyline-max-height-position",
        );
        m.literal("ly:skyline::get-height", "ly:skyline-height");
        m.sub(
            rx!(r#"[\t ]*\\(consists|remove)\s*"?Default_bar_line_engraver"?[\t ]*\n?"#),
            "",
        )?;
        Ok(())
    }),
    ([2, 23, 9], |m| {
        m.literal(
            "ly:percent-repeat-item-interface::",
            "ly:percent-repeat-interface::",
        );
        if m.source.contains("PercentRepeat.X-offset") {
            m.warn("Recalculate PercentRepeat.X-offset from the left edge of the span.");
        }
        Ok(())
    }),
    ([2, 23, 10], |m| {
        m.sub(rx!(r"automaticBars\s*=\s*##f"), "measureBarType = #'()")?;
        if m.source.contains("automaticBars") {
            m.warn("Replace automaticBars with a measureBarType setting.");
        }
        m.sub(rx!(r#"\\bar\s*"-""#), r#"\bar """#)?;
        m.sub(rx!(r#"BarType\s*=\s*"-""#), r#"BarType = """#)?;
        m.sub(
            rx!(r"(\\featherDurations\s+)#\(ly:make-moment\s+([0-9/]+)\)"),
            "${1}${2}",
        )?;
        m.sub(
            rx!(r#"\\(consists|remove) "?Chord_name_engraver"?"#),
            r"\${1} Chord_name_engraver \${1} Current_chord_text_engraver",
        )?;
        m.sub(
            rx!(r"\\RemoveEmpty(|Drum|Rhythmic|Tab)StaffContext"),
            r"\${1}Staff \RemoveEmptyStaves",
        )?;
        m.sub(
            rx!(r"\\AncientRemoveEmptyStaffContext"),
            r"\VaticanaStaff \RemoveEmptyStaves",
        )?;
        Ok(())
    }),
    ([2, 23, 11], |m| {
        m.sub(
            rx!(r#"\\bar\s*"(\.\||\.\|:|\[\|:|S|S\.\|:)""#),
            r#"\bar "${1}-|""#,
        )?;
        overrides(m)?;
        Ok(())
    }),
    ([2, 23, 12], |m| {
        m.sub(
            rx!(r"barAlways\s*=\s*##t"),
            "forbidBreakBetweenBarLines = ##f",
        )?;
        m.sub(
            rx!(r"barAlways\s*=\s*##f"),
            "forbidBreakBetweenBarLines = ##t",
        )?;
        if m.source.contains(r"\fine")
            && (m.source.contains(r"\repeat segno") || m.source.contains(r"\repeat volta"))
        {
            m.warn(r"Check music after \fine when unfolding repeats. Use \volta to exclude it.");
        }
        if rx!("GregorianTranscription(Staff|Voice)").is_match(m.source.as_ref())?
            && (m.source.contains("BreathingSign") || m.source.contains("Breathing_sign_engraver"))
        {
            m.warn("Review BreathingSign overrides on Gregorian staves. Use BarLine or Divisio.");
        }
        if rx!("(Mensural|Vaticana)(Staff|Voice)").is_match(m.source.as_ref())?
            && (m.source.contains("BreathingSign") || m.source.contains("Breathing_sign_engraver"))
        {
            m.warn("Review BreathingSign overrides on early music staves. Use Divisio.");
        }
        Ok(())
    }),
    ([2, 23, 13], |m| {
        m.literal("filtered-map", "(@ (srfi srfi-1) filter-map)");
        if m.source.contains("barAlways") {
            m.warn("Replace barAlways with the inverse forbidBreakBetweenBarLines setting.");
        }
        Ok(())
    }),
    ([2, 23, 14], |m| {
        if m.source.contains("ly:skylines-for-stencil") {
            m.warn("Check the axis in ly:skylines-for-stencil. Its meaning has been reversed.");
        }
        Ok(())
    }),
    ([2, 24, 0], |_| Ok(())),
];
