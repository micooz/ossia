use super::events::{Context, Event, Harmony, Id, Pitch, Tick};
use super::tablature::{attach_frames, Frame};
use super::{unsupported, Result};
use crate::invalid_events;
use crate::write::{emit_offset, Xml};
use crate::Check;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Harmonies = BTreeMap<Tick, Vec<(usize, Chord)>>;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Degree {
    pub value: i32,
    pub alter: i64,
    pub kind: &'static str,
}

pub(super) struct Chord {
    pub degrees: Vec<Degree>,
    pub root: Option<Pitch>,
    pub kind: &'static str,
    pub bass: Option<Pitch>,
    pub frame: Option<Frame>,
    pub visible: bool,
}

struct Track {
    parent: Id,
    staff: usize,
    chords: BTreeMap<Tick, Chord>,
}

pub(super) fn build_harmonies(
    contexts: &BTreeMap<Id, Context>,
    streams: &BTreeMap<Id, Vec<&Event>>,
    groups: &BTreeMap<Id, Vec<Id>>,
    end: Tick,
    source: &str,
    check: &Check<'_>,
) -> Result<BTreeMap<Id, Harmonies>> {
    let mut tracks = BTreeMap::<Id, Vec<Track>>::new();
    let mut fretboards = None;
    for context in contexts.values() {
        check()?;
        match context.kind.as_str() {
            "ChordNames" => {}
            "FretBoards" if fretboards.is_none() => {
                fretboards = Some(context);
                continue;
            }
            "FretBoards" => return Err(unsupported(source, &[], "multiple FretBoards tracks")),
            _ => continue,
        }

        let (part, staff) = groups
            .iter()
            .find_map(|(&part, staves)| {
                staves.iter().enumerate().find_map(|(index, &staff)| {
                    // A group-level track belongs to the first staff under that group.
                    let mut id = staff;
                    while id != 0 {
                        if id == context.parent {
                            return Some((part, index + 1));
                        }
                        id = contexts[&id].parent;
                    }
                    None
                })
            })
            .ok_or_else(|| unsupported(source, &[], "a harmony track without a target staff"))?;

        let mut chords = BTreeMap::new();
        for event in streams.get(&context.id).into_iter().flatten() {
            let chord = match event.kind.as_str() {
                "harmony" => {
                    let (pitches, bass, visible): Harmony = event.fields()?;
                    let mut chord = classify_chord(&pitches, &bass)
                        .ok_or_else(|| event.fail(source, "this chord symbol"))?;
                    chord.visible = visible;
                    chord
                }
                "no-chord" => {
                    let (visible,): (bool,) = event.fields()?;
                    Chord {
                        degrees: Vec::new(),
                        root: None,
                        kind: "none",
                        bass: None,
                        frame: None,
                        visible,
                    }
                }
                _ => continue,
            };
            if event.time >= end || chords.insert(event.time, chord).is_some() {
                return Err(event.fail(source, "a harmony without a unique score position"));
            }
        }
        tracks.entry(part).or_default().push(Track {
            parent: context.parent,
            staff,
            chords,
        });
    }

    if let Some(frames) = fretboards {
        let mut matching = tracks
            .values_mut()
            .flatten()
            .filter(|track| track.parent == frames.parent)
            .map(|track| &mut track.chords)
            .collect::<Vec<_>>();
        if matching.is_empty() {
            return Err(unsupported(
                source,
                &[],
                "fretboard diagrams without a matching chord track",
            ));
        }
        let events = streams.get(&frames.id).map(Vec::as_slice).unwrap_or(&[]);
        attach_frames(events, &mut matching, source)?;
    }

    Ok(tracks
        .into_iter()
        .map(|(part, tracks)| {
            let mut harmonies = Harmonies::new();
            for track in tracks {
                for (time, chord) in track.chords {
                    harmonies
                        .entry(time)
                        .or_default()
                        .push((track.staff, chord));
                }
            }
            (part, harmonies)
        })
        .collect())
}

pub(super) fn classify_chord(pitches: &[Pitch], bass: &[Pitch]) -> Option<Chord> {
    let root = *pitches.first()?;
    let chromatic = root.chromatic()?;
    let intervals = pitches
        .iter()
        .map(|p| {
            let scale_step =
                (i32::from(p.1) - i32::from(root.1)) * 7 + i32::from(p.0) - i32::from(root.0);
            Some((scale_step, p.chromatic()? - chromatic))
        })
        .collect::<Option<BTreeSet<_>>>()?;
    let intervals = intervals.into_iter().collect::<Vec<_>>();
    let (kind, degrees) = describe(&intervals)?;
    let bass = match bass {
        [] => None,
        [p] if p.chromatic().is_some() => Some(*p),
        _ => return None,
    };
    Some(Chord {
        root: Some(root),
        degrees,
        kind,
        bass,
        frame: None,
        visible: true,
    })
}

// Preserve diatonic spelling. A raised ninth is not a minor third even
// when the sounding pitch classes coincide.
fn describe(intervals: &[(i32, i64)]) -> Option<(&'static str, Vec<Degree>)> {
    let mut tones: BTreeMap<_, _> = intervals.iter().copied().collect();
    if tones.len() != intervals.len() || tones.remove(&0) != Some(0) || tones.is_empty() {
        return None;
    }
    let mut degrees = Vec::new();
    let third = tones.remove(&2);
    let fifth = tones.remove(&4);
    let seventh = tones.get(&6).copied();
    let (mut kind, base_fifth) = match (third, fifth, seventh) {
        (None, Some(7), _) if tones.get(&3) == Some(&5) => {
            tones.remove(&3);
            ("suspended-fourth", 7)
        }
        (None, Some(7), _) if tones.get(&1) == Some(&2) => {
            tones.remove(&1);
            ("suspended-second", 7)
        }
        (None, Some(7), None) if tones.is_empty() => ("power", 7),
        (Some(3), Some(6), Some(9)) => ("diminished-seventh", 6),
        (Some(3), Some(6), Some(10)) => ("half-diminished", 6),
        (Some(3), Some(6), None) => ("diminished", 6),
        (Some(4), Some(8), Some(10)) => ("augmented-seventh", 8),
        (Some(4), Some(8), None) => ("augmented", 8),
        (Some(3), _, Some(10)) => ("minor-seventh", 7),
        (Some(3), _, Some(11)) => ("major-minor", 7),
        (Some(4), _, Some(10)) => ("dominant", 7),
        (Some(4), _, Some(11)) => ("major-seventh", 7),
        (Some(3 | 4), _, None) if tones.get(&5) == Some(&9) => {
            tones.remove(&5);
            (
                if third == Some(3) {
                    "minor-sixth"
                } else {
                    "major-sixth"
                },
                7,
            )
        }
        (Some(3), _, _) => ("minor", 7),
        (Some(4), _, _) => ("major", 7),
        (None, Some(7), Some(10 | 11)) => {
            degrees.push(Degree {
                value: 3,
                alter: 0,
                kind: "subtract",
            });
            (
                if seventh == Some(10) {
                    "dominant"
                } else {
                    "major-seventh"
                },
                7,
            )
        }
        _ => return None,
    };
    if matches!(
        kind,
        "diminished-seventh"
            | "half-diminished"
            | "augmented-seventh"
            | "minor-seventh"
            | "major-minor"
            | "dominant"
            | "major-seventh"
    ) {
        tones.remove(&6);
    }
    match fifth {
        None => degrees.push(Degree {
            value: 5,
            alter: 0,
            kind: "subtract",
        }),
        Some(n) if n != base_fifth => degrees.push(Degree {
            value: 5,
            alter: n - base_fifth,
            kind: "alter",
        }),
        _ => {}
    }
    // Use an extended kind only if all its implied lower degrees exist.
    for (step, semitones) in [(8, 14), (10, 17), (12, 21)] {
        if tones.get(&step) != Some(&semitones) {
            break;
        }
        kind = match kind {
            "dominant" => "dominant-ninth",
            "major-seventh" => "major-ninth",
            "minor-seventh" => "minor-ninth",
            "dominant-ninth" => "dominant-11th",
            "major-ninth" => "major-11th",
            "minor-ninth" => "minor-11th",
            "dominant-11th" => "dominant-13th",
            "major-11th" => "major-13th",
            "minor-11th" => "minor-13th",
            _ => break,
        };
        tones.remove(&step);
    }
    // MusicXML added degrees are relative to the dominant scale.
    for (step, semitones) in tones {
        if !(1..=12).contains(&step) {
            return None;
        }
        let natural = 12 * i64::from(step / 7) + [0, 2, 4, 5, 7, 9, 10][(step % 7) as usize];
        degrees.push(Degree {
            value: step + 1,
            alter: semitones - natural,
            kind: "add",
        });
    }
    if degrees.iter().any(|d| !(-2..=2).contains(&d.alter)) {
        return None;
    }
    Some((kind, degrees))
}

pub(super) fn write_harmony(
    xml: &mut Xml,
    chord: &Chord,
    offset: Tick,
    staff: usize,
) -> Result<()> {
    let attributes: &[(&str, &str)] = if chord.visible {
        &[("placement", "above")]
    } else {
        &[("placement", "above"), ("print-object", "no")]
    };
    xml.start("harmony", attributes)?;
    xml.start("root", &[])?;
    if let Some(root) = chord.root {
        xml.value("root-step", root.step()?)?;
        if root.2 .0 != 0 {
            xml.value("root-alter", root.2.integer().ok_or_else(invalid_events)?)?;
        }
    } else {
        xml.text("root-step", &[("text", "")], "C")?;
    }
    xml.end("root")?;
    xml.value("kind", chord.kind)?;
    if let Some(bass) = chord.bass {
        xml.start("bass", &[])?;
        xml.value("bass-step", bass.step()?)?;
        if bass.2 .0 != 0 {
            xml.value("bass-alter", bass.2.integer().ok_or_else(invalid_events)?)?;
        }
        xml.end("bass")?;
    }
    for degree in &chord.degrees {
        xml.start("degree", &[])?;
        xml.value("degree-value", degree.value)?;
        xml.value("degree-alter", degree.alter)?;
        xml.value("degree-type", degree.kind)?;
        xml.end("degree")?;
    }
    if let Some(frame) = &chord.frame {
        frame.write(xml)?;
    }
    emit_offset(xml, offset)?;
    xml.value("staff", staff)?;
    xml.end("harmony")
}
