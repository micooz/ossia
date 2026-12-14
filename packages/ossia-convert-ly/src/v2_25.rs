// Adapted from LilyPond convertrules.py. See NOTICE for copyright and license.
use super::{duration, fonts, Rule};

pub(super) const RULES: &[Rule] = &[
    ([2, 25, 0], |m| {
        m.sub(
            rx!(r"(\\override (\w+\.)?StaffSymbol\.line-positions\s*=\s*)#'\(\)"),
            "${1}#ly:staff-symbol::calc-line-positions",
        )?;
        Ok(())
    }),
    ([2, 25, 1], |m| {
        if m.source.contains("string-regexp-substitute") {
            m.warn("Replace string-regexp-substitute with ly:regex-replace and ly:make-regex.");
        }
        if m.source.contains("uniqued-alist") {
            m.warn("Remove the empty second argument to uniqued-alist.");
        }
        Ok(())
    }),
    ([2, 25, 2], |m| {
        m.sub(
            rx!(r#"(?m)^(\s*\\include\s+"hel-arabic\.ly".*)"#),
            r#"${1}
\language "arabic""#,
        )?;
        Ok(())
    }),
    ([2, 25, 3], |m| {
        m.map(rx!(r"(?P<start>#\(\s*ly:make-moment\s+)(?P<numerator>\d+)(?P<separator>(/|\s+))(?P<denominator>\d+)(?P<end>\s*\))"), duration::length)?;
        m.sub(
            rx!(r"#\(\s*ly:make-moment\s+(\d+)\s*\)"),
            r"\musicLength 1*${1}",
        )?;
        m.sub(rx!(r"\\musicLength 1\*1(?!\S)"), r"\musicLength 1")?;
        Ok(())
    }),
    ([2, 25, 4], |m| {
        fonts::convert(m)?;
        m.sub(rx!(r#"\\override\s*\#'\(font-encoding\s+\.\s+fetaMusic\)\s*\\lookup\s*\#?"(?!brace)([^"]+)""#), r#"\musicglyph "${1}""#)?;
        m.sub(rx!(r#"\\override\s*\#'\(font-encoding\s+\.\s+fetaMusic\)\s*\{\s*\\lookup\s*\#?"(?!brace)([^"]+)"\s*\}"#), r#"\musicglyph "${1}""#)?;
        m.sub(
            rx!(r#"\\lookup\s*\#?"(?!brace)([^"]+)""#),
            r#"\musicglyph "${1}""#,
        )?;
        m.sub(
            rx!(r#"\(make-lookup-markup\s+"(?!brace)([^"]+)"\)"#),
            r#"(make-musicglyph-markup "${1}")"#,
        )?;
        m.sub(
            rx!(r#"#:lookup\s+"(?!brace)([^"]+)""#),
            r#"#:musicglyph "${1}""#,
        )?;
        m.sub(
            rx!(r"font-shape\s*=\s*#'caps"),
            "font-variant = #'small-caps",
        )?;
        m.sub(rx!(r"font-shape\s+#'caps"), "font-variant #'small-caps")?;
        m.sub(
            rx!(r"\(font-shape\s+\.\s+caps\)"),
            "(font-variant . small-caps)",
        )?;
        m.sub(rx!(r"\\medium"), r"\normal-weight")?;
        m.literal("make-medium-markup", "make-normal-weight-markup");
        m.sub(rx!("#:medium"), "#:normal-weight")?;
        m.sub(rx!(r"font-series\s*=\s*#'medium"), "font-series = #'normal")?;
        m.sub(rx!(r"font-series\s+#'medium"), "font-series #'normal")?;
        m.sub(
            rx!(r"\(font-series\s+\.\s+medium\)"),
            "(font-series . normal)",
        )?;
        if m.source.contains("repeatCommands")
            && (m.source.contains(r#"(volta ""#) || m.source.contains("(volta ,#{"))
        {
            m.warn(r"Check the font for repeatCommands labels and use \volta-number where needed.");
        }
        Ok(())
    }),
    ([2, 25, 5], |m| {
        m.sub(
            rx!(r"(text-)?font-defaults(?=\s*\.\s*[\w-]+\s*=)"),
            "property-defaults",
        )?;
        if m.source.contains("font-defaults") {
            m.warn("Merge font-defaults and text-font-defaults into property-defaults.");
        }
        if rx!(r#"(?m)^\\include\s+"gregorian.ly""#).is_match(m.source.as_ref())? {
            m.warn("Review the gregorian.ly include and wrap VaticanaStaff in VaticanaScore.");
        } else {
            fonts::gregorian(m)?;
        }
        m.sub(rx!(r"\\roman\b"), r"\serif")?;
        m.literal("make-roman-markup", "make-serif-markup");
        if rx!(r"#:roman\b(?!-)").is_match(m.source.as_ref())? {
            m.warn("Check whether #:roman in Scheme markup should become #:serif.");
        }
        m.sub(rx!(r"(font-family\s*=\s*[#$]')roman"), "${1}serif")?;
        m.sub(rx!(r"(font-family\s+[#$]')roman"), "${1}serif")?;
        m.sub(
            rx!(r"(\(\s*font-family\s+\.\s+)roman(\s*\))"),
            "${1}serif${2}",
        )?;
        m.sub(rx!(r"(fonts\s*\.\s*)roman(\s*=\s*)"), "${1}serif${2}")?;
        Ok(())
    }),
    ([2, 25, 6], |m| {
        m.sub(rx!(r"\bBarCheck\b"), "BarCheckEvent")?;
        m.sub(
            rx!(r"((?<!-)(?<!property-defaults\.)\bfonts\s*\.\s*[\w-]+\s*=)"),
            "property-defaults.${1}",
        )?;
        if rx!(r"\\text@end@").is_match(m.source.as_ref())? && !m.source.contains("text =") {
            m.warn(r"Replace \text with \serif, \sans or \typewriter.");
        }
        Ok(())
    }),
    ([2, 25, 8], |m| {
        if rx!(r"\bsubdivideBeams\b").is_match(m.source.as_ref())? {
            m.warn("Review subdivideBeams at each time signature. Check beamMinimumSubdivision, beamMaximumSubdivision and respectIncompleteBeams.");
        }
        Ok(())
    }),
    ([2, 25, 9], |m| {
        m.literal("in-note-padding", "in-note-system-padding");
        Ok(())
    }),
    ([2, 25, 11], |m| {
        m.sub(
            rx!(r"BassFigureContinuation\.padding"),
            "BassFigureContinuation.bound-details.left.padding",
        )?;
        Ok(())
    }),
    ([2, 25, 12], |m| {
        m.literal("single-digit", "single-number");
        Ok(())
    }),
    ([2, 25, 13], |m| {
        m.sub(
            rx!(r"([#$]\(\s*ly:set-option\s+'pixel-format\s+)'(.*?)(\s*\))"),
            r#"${1}"${2}"${3}"#,
        )?;
        m.sub(
            rx!(r"([#$]\(\s*ly:set-option\s+'separate-page-formats\s+)'(.*?)(\s*\))"),
            r#"${1}"${2}"${3}"#,
        )?;
        m.sub(
            rx!(r"([#$]\(\s*ly:set-option\s+'tall-page-formats\s+)'(.*?)(\s*\))"),
            r#"${1}"${2}"${3}"#,
        )?;
        Ok(())
    }),
    ([2, 25, 18], |m| {
        m.literal("scripts.upbow", "scripts.uupbow");
        m.literal("scripts.downbow", "scripts.udownbow");
        Ok(())
    }),
    ([2, 25, 22], |m| {
        m.sub(rx!(r"(\(\s*)base-length(\s)"), "${1}beat-base${2}")?;
        duration::assignment(m, "baseMoment", "beatBase")?;
        m.sub(
            rx!(r"(\\overrideTimeSignatureSettings\s+\d+/\d+\s+)(\d+/\d+)\b"),
            "${1}#${2}",
        )?;
        m.sub(
            rx!(r"(\(\s*)duration-length(\s)"),
            "${1}ly:duration->number${2}",
        )?;
        m.sub(
            rx!(r"(\(\s*)ly:duration-length(\s)"),
            "${1}ly:duration->moment${2}",
        )?;
        Ok(())
    }),
    ([2, 25, 23], |m| {
        duration::assignment(
            m,
            "maximumBeamSubdivisionInterval",
            "beamMaximumSubdivision",
        )?;
        m.sub(
            rx!(r"(\\unset\s+)maximumBeamSubdivisionInterval"),
            "${1}beamMaximumSubdivision",
        )?;
        duration::assignment(
            m,
            "minimumBeamSubdivisionInterval",
            "beamMinimumSubdivision",
        )?;
        m.sub(
            rx!(r"(\\unset\s+)minimumBeamSubdivisionInterval"),
            "${1}beamMinimumSubdivision",
        )?;
        m.sub(
            rx!(r"\btempoWholesPerMinute\b"),
            "tempoWholesPerMinuteAsMoment",
        )?;
        duration::assignment(m, "tempoWholesPerMinuteAsMoment", "tempoWholesPerMinute")?;
        m.sub(
            rx!(r"\bvoltaSpannerDuration\b"),
            "voltaSpannerDurationAsMoment",
        )?;
        duration::assignment(m, "voltaSpannerDurationAsMoment", "voltaSpannerDuration")?;
        duration::assignment(m, "minimumPageTurnLength", "pageTurnMinimumRestLength")?;
        duration::assignment(
            m,
            "minimumRepeatLengthForPageTurn",
            "pageTurnMinimumRepeatLength",
        )?;
        m.sub(rx!(r"\bcompletionUnit\b"), "completionUnitAsMoment")?;
        duration::assignment(m, "completionUnitAsMoment", "completionUnit")?;
        m.sub(rx!(r"\bgridInterval\b"), "gridIntervalAsMoment")?;
        duration::assignment(m, "gridIntervalAsMoment", "gridInterval")?;
        m.sub(
            rx!(r"\bproportionalNotationDuration\b"),
            "proportionalNotationDurationAsMoment",
        )?;
        duration::assignment(
            m,
            "proportionalNotationDurationAsMoment",
            "proportionalNotationDuration",
        )?;
        m.sub(
            rx!(r"\btupletSpannerDuration\b"),
            "tupletSpannerDurationAsMoment",
        )?;
        duration::assignment(m, "tupletSpannerDurationAsMoment", "tupletSpannerDuration")?;
        m.sub(
            rx!(r"(\(\s*)calculate-compound-base-beat(\s)"),
            "${1}calculate-compound-beat-base-as-moment${2}",
        )?;
        m.sub(
            rx!(r"(\(\s*)calculate-compound-measure-length(\s)"),
            "${1}calculate-compound-measure-length-as-moment${2}",
        )?;
        m.sub(rx!(r"\bmeasureLength\b"), "measureLengthAsMoment")?;
        duration::assignment(m, "measureLengthAsMoment", "measureLength")?;
        Ok(())
    }),
    ([2, 25, 24], |m| {
        if rx!("(Unisono|SoloOne|SoloTwo)Event").is_match(m.source.as_ref())? {
            m.warn("Use PartCombineEvent with the appropriate part-combine-status.");
        }
        if rx!("(unisono|solo-one|solo-two)-event").is_match(m.source.as_ref())? {
            m.warn("Use part-combine-event and set part-combine-status.");
        }
        if rx!("make-part-combine-(marks|context-changes)").is_match(m.source.as_ref())? {
            m.warn("Review the state-machine argument and call order for make-part-combine-marks and make-part-combine-context-changes.");
        }
        m.sub(
            rx!(r"(\\pushContextProperty)\s+(\S+)(\s+)"),
            r"${1} ${2} \set ${2} = ",
        )?;
        Ok(())
    }),
    ([2, 25, 25], |m| {
        m.sub(rx!(r"\bellipsis-direction\b"), "passage-direction")?;
        if m.source.contains("maximumBeamSubdivisionInterval") {
            return Err("Manual conversion required for maximumBeamSubdivisionInterval".into());
        }
        if m.source.contains("minimumBeamSubdivisionInterval") {
            return Err("Manual conversion required for minimumBeamSubdivisionInterval".into());
        }
        Ok(())
    }),
    ([2, 25, 26], |m| {
        m.sub(rx!(r"(\(\s*)empty-music(\s*\))"), "(make-music 'Music)")?;
        Ok(())
    }),
    ([2, 25, 28], |m| {
        m.sub(rx!(r"\btimeSignatureFraction\s*="), "timeSignature =")?;
        m.sub(
            rx!(r"(\\unset\s+[A-Z][a-zA-Z]+\s*\.\s*)?timeSignatureFraction\b"),
            "${1}timeSignature",
        )?;
        Ok(())
    }),
    ([2, 25, 30], |m| {
        m.sub(
            rx!(r"(TimeSignature\s*\.\s*)fraction\b"),
            "${1}time-signature",
        )?;
        m.sub(rx!(r"\benablePolymeter\b"), "enablePerStaffTiming")?;
        Ok(())
    }),
    ([2, 25, 31], |m| {
        if rx!(r"[_^]\s*\\([rl]toe|[rl]heel)").is_match(m.source.as_ref())? {
            m.warn("Use toeHeelStyle to control pedal marks. Direction modifiers are ignored.");
        }
        Ok(())
    }),
    ([2, 25, 32], |m| {
        m.sub(rx!(r"\bbottom-space\b"), "bottom-padding")?;
        m.sub(
            rx!(r"\bTimeSignatureEvent\b"),
            "ReferenceTimeSignatureEvent",
        )?;
        m.sub(
            rx!(r"\bTimeSignatureMusic\b"),
            "ReferenceTimeSignatureMusic",
        )?;
        m.sub(
            rx!(r"\btime-signature-event\b"),
            "reference-time-signature-event",
        )?;
        m.sub(
            rx!(r"\btime-signature-music\b"),
            "reference-time-signature-music",
        )?;
        Ok(())
    }),
    ([2, 25, 33], |m| {
        m.sub(rx!(r"\\compoundMeter"), r"\timeAbbrev")?;
        Ok(())
    }),
    ([2, 25, 34], |m| {
        m.literal("ly:arpeggio::brew-chord-bracket", "ly:chord-bracket::print");
        m.literal("ly:arpeggio::brew-chord-slur", "ly:chord-slur::print");
        Ok(())
    }),
    ([2, 25, 35], |m| {
        m.sub(rx!(r#""?\\\\?%"?\s*=\s*\\repeat\s*percent\s*\\etc\b"#), "")?;
        if rx!(r#""?\\\\?%"?\s*="#).is_match(m.source.as_ref())? {
            m.warn(r"Rename the custom \% command to avoid conflicting with percent repeats.");
        }
        m.sub(rx!(r#""?\\\\?\*"?\s*=\s*\\repeat\s*unfold\s*\\etc\b"#), "")?;
        if rx!(r#""?\\\\?\*"?\s*="#).is_match(m.source.as_ref())? {
            m.warn(r"Rename the custom \* command to avoid conflicting with unfolded repeats.");
        }
        m.sub(
            rx!(r"\balteration->text-accidental-markup\b"),
            "accidental->text-markup",
        )?;
        m.sub(
            rx!(r"\bchord-name->german-markup\b"),
            "chord-name:german-markup",
        )?;
        m.sub(
            rx!(r"\bchord-name->italian-markup\b"),
            "chord-name:italian-markup",
        )?;
        m.sub(
            rx!(r"\bnote-name->german-markup\b"),
            "chord-name:german-lowercase-name-markup",
        )?;
        m.sub(rx!(r"\bnote-name->markup\b"), "(chord-name:markup #f)")?;
        m.sub(rx!(r"\bnote-name->string\b"), "pitch->name")?;
        if rx!(r"(?s)\\language\b.*\\(german|semiGerman|italian|french)Chords\b")
            .is_match(m.source.as_ref())?
        {
            m.warn(r"Check chord spellings. The chord language is now independent of \language.");
        }
        m.sub(rx!(r"\\semiGermanChords\b"), r"\norwegianChords")?;
        Ok(())
    }),
    ([2, 25, 80], |m| {
        m.literal("Output_property_engraver", "Apply_output_engraver");
        m.sub(rx!(r"\\norwegianChords\b"), r"\semiGermanChords")?;
        Ok(())
    }),
    ([2, 26, 0], |_| Ok(())),
];
