//! Note and chord suffixes. Only fixed commands and checked numbers enter the music.
use super::{Duration, Expression, Stream, StreamElement};
use crate::articulations::{Articulation, ArticulationKind, Finger};
use crate::expressions::OrnamentKind;

pub(super) fn ornament(kind: OrnamentKind) -> Option<&'static str> {
    use OrnamentKind::*;
    Some(match kind {
        Trill => r"\trill",
        Turn => r"\turn",
        InvertedTurn => r"\reverseturn",
        Mordent => r"\mordent",
        InvertedMordent => r"\prall",
        Shake => r"\prallprall",
        Schleifer => r#"^\markup \musicglyph "scripts.bachschleifer""#,
        Ornament | Tremolo => return None,
    })
}

pub(super) fn tremolo(expressions: &[Expression], duration: Option<&Duration>) -> Option<String> {
    let strokes = expressions.iter().find_map(|expression| match expression {
        Expression::Ornament(mark) if mark.kind() == OrnamentKind::Tremolo => {
            Some(mark.number_of_marks())
        }
        _ => None,
    })?;
    if strokes == 0 {
        return None;
    }
    let base = duration?.type_and_dots()?.0.type_number()?.max(4.0) as u32;
    Some(format!(":{}", base << strokes))
}

/// Hidden rests become spacers. Visible rests, including those in silent
/// voices, still participate in polyphonic layout.
pub(super) fn one_written_voice(voices: &[&Stream]) -> bool {
    let mut written = 0;
    for voice in voices {
        let mut active = false;
        for event in voice.events() {
            if event.display_staff.is_some() {
                return false;
            }
            active |= match event.element() {
                StreamElement::Rest(rest) => !rest.hidden(),
                StreamElement::Note(_) | StreamElement::Chord(_) => true,
                StreamElement::Dynamic(_)
                | StreamElement::Clef(_)
                | StreamElement::TimeSignature(_)
                | StreamElement::KeySignature(_)
                | StreamElement::Key(_) => false,
                _ => return false,
            };
        }
        written += usize::from(active);
    }
    written == 1
}

pub(super) fn articulations(
    post: &mut Vec<String>,
    marks: &[Articulation],
    per_pitch: bool,
    automatic_staccato: bool,
) {
    use ArticulationKind::*;
    let mut short = false;
    for mark in marks {
        let kind = mark.kind();
        if kind.is_staccato() && std::mem::replace(&mut short, true) {
            continue;
        }
        let command = match kind {
            Accent => r"\accent",
            StrongAccent => r"\marcato",
            Staccato | Spiccato => r"\staccato",
            Staccatissimo => r"\staccatissimo",
            Tenuto => r"\tenuto",
            DetachedLegato => r"\portato",
            BreathMark => r"\breathe",
            Caesura => r"\caesura",
            UpBow => r"\upbow",
            DownBow => r"\downbow",
            OpenString => r"\open",
            StringThumbPosition => r"\thumb",
            Stopped => r"\stopped",
            SnapPizzicato => r"\snappizzicato",
            Fingering if per_pitch => {
                if let Some(Finger::Number(number @ 0..=9)) = mark.finger() {
                    post.push(format!("-{number}"));
                }
                continue;
            }
            StringIndication if per_pitch && (1..=9).contains(&mark.number()) => {
                post.push(format!("\\{}", mark.number()));
                continue;
            }
            _ => continue,
        };
        let direction = match (kind.is_staccato(), mark.placement()) {
            (true, Some("above")) => "^",
            (true, Some("below")) => "_",
            (true, None) if automatic_staccato && matches!(kind, Staccato | Spiccato) => {
                r"-\tweak direction #ly:script-interface::calc-direction "
            }
            _ => "",
        };
        post.push(format!("{direction}{command}"));
    }
}
