use super::{TimeSignature, meter_value};
use crate::meter::TimeRelation;

fn markup(meter: &TimeSignature) -> String {
    match meter.symbol() {
        Some("common") => return r#"\musicglyph "timesig.C44""#.into(),
        Some("cut") => return r#"\musicglyph "timesig.C22""#.into(),
        Some("single-number") => return format!(r#"\number "{}""#, meter.numerator()),
        _ => {}
    }
    let ratio = if meter.ratio_string().contains('+') {
        meter_value(meter)
    } else {
        format!("#'({} . {})", meter.numerator(), meter.denominator())
    };
    format!(r"\compound-meter {ratio}")
}

pub(super) fn override_text(meter: &TimeSignature) -> String {
    let Some((relation, other)) = &meter.alternate else {
        return String::new();
    };
    let primary = markup(meter);
    let alternate = markup(other);
    let right = match relation {
        TimeRelation::Parentheses => format!(r"\parenthesize {alternate}"),
        TimeRelation::Bracket => format!(r"\bracket \pad-around #0.3 {alternate}"),
        TimeRelation::Equals => format!(r#"\lower #1 \number "=" {alternate}"#),
        TimeRelation::Hyphen => format!(r#"\lower #0.55 \number "–" {alternate}"#),
        TimeRelation::Slash => format!(r#"\lower #1 \number "/" {alternate}"#),
        TimeRelation::Space => alternate,
    };
    format!(
        r"\once \override Staff.TimeSignature.stencil = #ly:text-interface::print \once \override Staff.TimeSignature.text = \markup \vcenter \line {{ {primary} {right} }} "
    )
}
