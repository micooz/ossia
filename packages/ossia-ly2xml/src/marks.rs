use crate::events::{Event, RawSound};
use crate::write::Xml;
use crate::{invalid_events, Result};
use std::collections::BTreeSet;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Mark {
    Articulation(&'static str),
    Ornament(&'static str),
    Technical(&'static str),
    Fermata(&'static str),
    Finger(u8),
    TrillLine(&'static str),
    GlissStop(u8),
    GlissStart(u8),
}

impl Mark {
    pub fn articulation(name: &str) -> Option<Self> {
        use Mark::*;
        Some(match name {
            "staccato" => Articulation("staccato"),
            "staccatissimo" => Articulation("staccatissimo"),
            "tenuto" => Articulation("tenuto"),
            "accent" => Articulation("accent"),
            "marcato" => Articulation("strong-accent"),
            "portato" => Articulation("detached-legato"),
            "trill" => Ornament("trill-mark"),
            "turn" => Ornament("turn"),
            "reverseturn" => Ornament("inverted-turn"),
            "mordent" => Ornament("mordent"),
            "prall" => Ornament("inverted-mordent"),
            "prallprall" => Ornament("shake"),
            "fermata" => Fermata("normal"),
            "shortfermata" => Fermata("angled"),
            "longfermata" => Fermata("square"),
            "verylongfermata" => Fermata("double-square"),
            "upbow" => Technical("up-bow"),
            "downbow" => Technical("down-bow"),
            "flageolet" => Technical("harmonic"),
            "open" => Technical("open-string"),
            "stopped" => Technical("stopped"),
            "thumb" => Technical("thumb-position"),
            "snappizzicato" => Technical("snap-pizzicato"),
            _ => return None,
        })
    }

    pub fn finger(value: &str) -> Result<Self> {
        Ok(Self::Finger(value.parse().map_err(|_| invalid_events())?))
    }
}

pub(super) fn write_marks(xml: &mut Xml, marks: BTreeSet<Mark>) -> Result<()> {
    use Mark::*;
    let mut group = None;
    for mark in marks {
        let next = match mark {
            Articulation(_) => Some("articulations"),
            Ornament(_) | TrillLine(_) => Some("ornaments"),
            Technical(_) | Finger(_) => Some("technical"),
            _ => None,
        };
        if next != group {
            if let Some(tag) = group {
                xml.end(tag)?;
            }
            if let Some(tag) = next {
                xml.start(tag, &[])?;
            }
            group = next;
        }
        match mark {
            Articulation(tag) | Ornament(tag) | Technical(tag) => xml.empty(tag, &[])?,
            Fermata(shape) => xml.value("fermata", shape)?,
            Finger(digit) => xml.value("fingering", digit)?,
            TrillLine(side) => xml.empty("wavy-line", &[("type", side)])?,
            GlissStart(number) | GlissStop(number) => xml.empty(
                "glissando",
                &[
                    (
                        "type",
                        if matches!(mark, GlissStart(_)) {
                            "start"
                        } else {
                            "stop"
                        },
                    ),
                    ("number", &number.to_string()),
                ],
            )?,
        }
    }
    if let Some(tag) = group {
        xml.end(tag)?;
    }
    Ok(())
}

pub(super) fn add_articulation(
    marks: &mut Vec<Mark>,
    name: &str,
    event: &Event,
    warnings: &mut crate::Warnings<'_>,
) {
    if let Some(mark) = Mark::articulation(name) {
        marks.push(mark);
    } else {
        warnings.omit(event, &format!("unsupported articulation {name}"));
    }
}

pub(super) fn trill_lines(
    voice: &mut crate::notes::Voice,
    events: &[&Event],
    warnings: &mut crate::Warnings<'_>,
) -> Result<()> {
    let mut start: Option<&Event> = None;
    for e in events
        .iter()
        .copied()
        .filter(|e| e.kind == "trill-span-event")
    {
        let (side,): (i8,) = e.fields()?;
        if e.grace != 0 || !voice.notes.contains_key(&e.time) {
            warnings.omit(e, "a trill endpoint without a regular note");
            continue;
        }
        match (side, start) {
            (-1, None) => start = Some(e),
            (1, Some(first)) if first.time < e.time => {
                let marks = &mut voice
                    .notes
                    .get_mut(&first.time)
                    .ok_or_else(invalid_events)?
                    .articulations;
                marks.push(Mark::Ornament("trill-mark"));
                marks.push(Mark::TrillLine("start"));
                voice
                    .notes
                    .get_mut(&e.time)
                    .ok_or_else(invalid_events)?
                    .articulations
                    .push(Mark::TrillLine("stop"));
                start = None;
            }
            _ => warnings.omit(e, "an unmatched trill endpoint"),
        }
    }
    if let Some(e) = start {
        warnings.omit(e, "an unclosed trill line");
    }
    Ok(())
}

type HeadMarks<'a> = HashMap<(RawSound, &'a Vec<usize>), Vec<Mark>>;
pub(super) fn glissandi<'a>(
    frame: &[&'a Event],
    warnings: &mut crate::Warnings<'_>,
) -> Result<HeadMarks<'a>> {
    let mut glisses = HashMap::<_, Vec<Mark>>::new();
    for e in frame {
        if matches!(e.kind.as_str(), "gliss-start" | "gliss-stop") {
            let (sound, number): (RawSound, u8) = e.fields()?;
            if !(1..=16).contains(&number) {
                return Err(invalid_events());
            }
            glisses
                .entry((sound, &e.position))
                .or_default()
                .push(if e.kind == "gliss-start" {
                    Mark::GlissStart(number)
                } else {
                    Mark::GlissStop(number)
                });
        }
    }
    if let Some(raw) = frame.iter().find(|e| e.kind == "glissando") {
        if !frame.iter().any(|e| e.kind == "gliss-start") {
            warnings.omit(raw, "a glissando without resolved endpoints");
        }
    }
    Ok(glisses)
}
