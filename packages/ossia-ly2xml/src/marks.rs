use crate::events::{Context, Event, Id, RawSound, Tick};
use crate::notes::Voice;
use crate::write::Xml;
use crate::{invalid_events, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Mark {
    LetRing,
    RepeatTie,
    Articulation(&'static str, i8),
    Ornament(&'static str),
    Technical(&'static str),
    Fermata(&'static str),
    Finger(u8),
    // BTreeSet order closes an earlier span before opening the next.
    TrillStop,
    TrillStart,
    TrillSingle,
    GlissStop(u8),
    GlissStart(u8),
}

impl Mark {
    pub fn articulation(name: &str, placement: i8) -> Option<Self> {
        use Mark::*;
        Some(match name {
            "staccato" => Articulation("staccato", placement),
            "staccatissimo" => Articulation("staccatissimo", placement),
            "tenuto" => Articulation("tenuto", placement),
            "espressivo" => Articulation("soft-accent", placement),
            "accent" => Articulation("accent", placement),
            "marcato" => Articulation("strong-accent", placement),
            "portato" => Articulation("detached-legato", placement),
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

#[derive(serde::Deserialize)]
pub(super) struct RawArticulation(pub String, #[serde(default)] pub i8);

// An ornament on a spacer may be printed over another voice. Resolve only
// a single head on the same staff, accounting for cross-staff voices.
pub(super) fn resolve_spacer_ornaments(
    contexts: &BTreeMap<Id, Context>,
    events: &mut [Event],
) -> Result<()> {
    let mut skips = HashSet::new();
    let mut changes = BTreeMap::new();
    for event in events.iter() {
        match event.kind.as_str() {
            "skip" if event.grace == 0 => {
                skips.insert((event.id, event.time));
            }
            "voice-staff" => {
                let (target,): (Id,) = event.fields()?;
                changes.insert((event.id, event.time, event.grace), target);
            }
            _ => {}
        }
    }
    let staff = |e: &Event| {
        changes
            .range((e.id, Tick::MIN, Tick::MIN)..=(e.id, e.time, 0))
            .next_back()
            .map_or_else(|| contexts[&e.id].parent, |(_, &id)| id)
    };
    let mut pending = Vec::new();
    let mut owners = HashMap::new();
    for (index, e) in events.iter().enumerate() {
        if e.kind == "articulation-event" && e.grace == 0 && skips.contains(&(e.id, e.time)) {
            let RawArticulation(name, placement) = e.fields()?;
            if matches!(
                Mark::articulation(&name, placement),
                Some(Mark::Ornament(_))
            ) {
                let key = (staff(e), e.time);
                owners.insert(key, Vec::new());
                pending.push((index, key));
            }
        }
    }
    if pending.is_empty() {
        return Ok(());
    }
    for e in events.iter().filter(|e| e.kind == "note" && e.grace == 0) {
        if let Some(heads) = owners.get_mut(&(staff(e), e.time)) {
            heads.push(e.id);
        }
    }
    for (index, key) in pending {
        if let [voice] = owners[&key].as_slice() {
            events[index].id = *voice;
        }
    }
    Ok(())
}

pub(super) fn write_marks(xml: &mut Xml, marks: BTreeSet<Mark>) -> Result<()> {
    use Mark::*;
    let mut group = None;
    for mark in marks {
        let next = match mark {
            Articulation(..) => Some("articulations"),
            Ornament(_) | TrillStop | TrillStart | TrillSingle => Some("ornaments"),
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
            Articulation(tag, placement) => {
                let attrs: &[(&str, &str)] = match placement {
                    1 => &[("placement", "above")],
                    -1 => &[("placement", "below")],
                    _ => &[],
                };
                xml.empty(tag, attrs)?;
            }
            Ornament(tag) | Technical(tag) => xml.empty(tag, &[])?,
            LetRing => xml.empty("tied", &[("type", "let-ring")])?,
            RepeatTie => {
                // An incoming printed tie has both ends on this head.
                // It does not join two attacks in the playback stream.
                xml.empty("tied", &[("type", "stop")])?;
                xml.empty("tied", &[("type", "start")])?;
            }
            Fermata(shape) => xml.value("fermata", shape)?,
            Finger(digit) => xml.value("fingering", digit)?,
            TrillStop => xml.empty("wavy-line", &[("type", "stop")])?,
            TrillStart => xml.empty("wavy-line", &[("type", "start")])?,
            TrillSingle => {
                xml.empty("wavy-line", &[("type", "start")])?;
                xml.empty("wavy-line", &[("type", "stop")])?;
            }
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
    placement: i8,
    event: &Event,
    warnings: &mut crate::Warnings<'_>,
) {
    if let Some(mark) = Mark::articulation(name, placement) {
        marks.push(mark);
    } else {
        warnings.omit(event, &format!("unsupported articulation {name}"));
    }
}

pub(super) fn trill_lines(
    voice: &mut Voice,
    events: &[&Event],
    warnings: &mut crate::Warnings<'_>,
) -> Result<()> {
    let mut start = None;
    for event in events.iter().filter(|e| e.kind == "trill-span-event") {
        let (side,): (i8,) = event.fields()?;
        if event.grace != 0 || !voice.notes.contains_key(&event.time) {
            warnings.omit(event, "a trill endpoint without a regular note");
            continue;
        }
        if !matches!(side, -1 | 1) {
            return Err(invalid_events());
        }
        // LilyPond closes the active trill on the next start, even
        // without an explicit stop. An open final trill runs to the end.
        if let Some(from) = start.take() {
            trill_span(voice, from, event.time)?;
        } else if side == 1 {
            warnings.omit(event, "an unmatched trill endpoint");
        }
        if side == -1 {
            start = Some(event.time);
        }
    }
    if let Some(from) = start {
        let (&last, _) = voice.notes.last_key_value().ok_or_else(invalid_events)?;
        trill_span(voice, from, last)?;
    }
    Ok(())
}

fn trill_span(voice: &mut Voice, from: Tick, to: Tick) -> Result<()> {
    let marks = &mut voice
        .notes
        .get_mut(&from)
        .ok_or_else(invalid_events)?
        .articulations;
    marks.push(Mark::Ornament("trill-mark"));
    if from == to {
        marks.push(Mark::TrillSingle);
    } else {
        marks.push(Mark::TrillStart);
        voice
            .notes
            .get_mut(&to)
            .ok_or_else(invalid_events)?
            .articulations
            .push(Mark::TrillStop);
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
