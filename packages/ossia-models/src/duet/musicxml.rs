//! Serialize predicted score positions as MusicXML.

use super::{DuetBar, DuetScore, DuetScoreNote};
use anyhow::{bail, Context, Result};
use std::fmt::Write;

#[derive(Clone, Copy)]
struct Segment<'a> {
    note: &'a DuetScoreNote,
    start: u64,
    end: u64,
    tie_stop: bool,
    tie_start: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct WrittenDuration {
    kind: &'static str,
    dots: u8,
    ratio: Option<(u64, u64)>,
}

fn written_duration(ticks: u64) -> WrittenDuration {
    const VALUES: [(&str, u64); 11] = [
        ("maxima", 15360),
        ("long", 7680),
        ("breve", 3840),
        ("whole", 1920),
        ("half", 960),
        ("quarter", 480),
        ("eighth", 240),
        ("16th", 120),
        ("32nd", 60),
        ("64th", 30),
        ("128th", 15),
    ];
    for (kind, base) in VALUES {
        for dots in 0..=2 {
            let factor = (1u64 << (dots + 1)) - 1;
            let divisor = 1u64 << dots;
            if base * factor == ticks.saturating_mul(divisor) {
                return WrittenDuration {
                    kind,
                    dots,
                    ratio: None,
                };
            }
        }
    }
    // Prefer conventional triplets before falling back to an exact rational value.
    for (kind, base) in VALUES {
        if base * 2 == ticks.saturating_mul(3) {
            return WrittenDuration {
                kind,
                dots: 0,
                ratio: Some((3, 2)),
            };
        }
    }
    let (kind, base) = VALUES
        .into_iter()
        .min_by_key(|(_, base)| base.abs_diff(ticks))
        .unwrap();
    let mut a = base;
    let mut b = ticks;
    while b != 0 {
        (a, b) = (b, a % b);
    }
    WrittenDuration {
        kind,
        dots: 0,
        ratio: Some((base / a, ticks / a)),
    }
}

fn split_unusual_duration(ticks: u64) -> Option<(u64, u64)> {
    let value = written_duration(ticks);
    if value.ratio.is_none() || value.ratio == Some((3, 2)) {
        return None;
    }
    // Prefer tied standard values to a spurious tuplet such as 4:5.
    const VALUES: [u64; 27] = [
        15360, 11520, 7680, 5760, 3840, 2880, 1920, 1440, 960, 720, 480, 360, 320, 240, 180, 160,
        120, 90, 80, 60, 45, 40, 30, 20, 15, 10, 5,
    ];
    VALUES
        .into_iter()
        .filter(|part| *part < ticks)
        .find_map(|first| {
            let second = ticks - first;
            let is_simple =
                |duration| matches!(written_duration(duration).ratio, None | Some((3, 2)));
            (is_simple(first) && is_simple(second)).then_some((first, second))
        })
}

/// Serialize DuET's raw model score while retaining note positions and staves.
pub fn write_musicxml(score: &DuetScore) -> Result<String> {
    if score.notes.is_empty() || score.bars.is_empty() {
        bail!("DuET score is empty");
    }
    if score.bars[0].start_tick != 0
        || score.bars.iter().any(|bar| {
            bar.length_tick == 0
                || bar.numerator == 0
                || bar.denominator == 0
                || !(-7..=7).contains(&bar.key_fifths)
        })
        || score.bars.windows(2).any(|bars| {
            bars[0].start_tick.checked_add(bars[0].length_tick) != Some(bars[1].start_tick)
        })
        || score.notes.iter().any(|note| {
            note.pitch > 127 || note.staff > 1 || (note.grace != (note.duration_tick == 0))
        })
    {
        bail!("invalid DuET score");
    }
    let mut bars = score.bars.clone();
    let max_end = score
        .notes
        .iter()
        .map(|n| n.start_tick.saturating_add(n.duration_tick))
        .max()
        .unwrap();
    let max_start = score.notes.iter().map(|n| n.start_tick).max().unwrap();
    while bars
        .last()
        .unwrap()
        .start_tick
        .saturating_add(bars.last().unwrap().length_tick)
        < max_end
        || bars
            .last()
            .unwrap()
            .start_tick
            .saturating_add(bars.last().unwrap().length_tick)
            <= max_start
    {
        let last = bars.last().unwrap();
        if last.length_tick == 0 || bars.len() >= 100_000 {
            bail!("invalid DuET score extent");
        }
        let start_tick = last
            .start_tick
            .checked_add(last.length_tick)
            .context("bar time overflow")?;
        bars.push(DuetBar {
            start_tick,
            length_tick: last.length_tick,
            numerator: last.numerator,
            denominator: last.denominator,
            key_fifths: last.key_fifths,
        });
    }
    let mut xml=String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><score-partwise version=\"4.0\"><part-list><score-part id=\"P1\"><part-name>Right hand</part-name></score-part><score-part id=\"P2\"><part-name>Left hand</part-name></score-part></part-list>");
    for staff in 0..2 {
        write!(xml, "<part id=\"P{}\">", staff + 1)?;
        let mut notes: Vec<_> = score
            .notes
            .iter()
            .filter(|n| usize::from(n.staff) == staff)
            .collect();
        notes.sort_by_key(|n| (n.start_tick, !n.grace, n.input_id));
        let mut staff_lanes: Vec<Vec<&DuetScoreNote>> = Vec::new();
        for note in notes {
            let finish = note
                .start_tick
                .checked_add(note.duration_tick)
                .context("note time overflow")?;
            let lane = staff_lanes.iter().position(|lane| {
                lane.last().is_none_or(|last| {
                    last.voice == note.voice
                        && (last.start_tick.saturating_add(last.duration_tick) <= note.start_tick
                            || (last.start_tick == note.start_tick
                                && last.start_tick.saturating_add(last.duration_tick) == finish
                                && !last.grace
                                && !note.grace))
                })
            });
            if let Some(lane) = lane {
                staff_lanes[lane].push(note);
            } else {
                staff_lanes.push(vec![note]);
            }
        }
        for (bar_index, bar) in bars.iter().enumerate() {
            let end = bar
                .start_tick
                .checked_add(bar.length_tick)
                .context("bar time overflow")?;
            if bar.length_tick == 0 {
                bail!("empty DuET bar");
            }
            let mut lanes: Vec<(usize, Vec<Segment<'_>>)> = Vec::new();
            for (lane, notes) in staff_lanes.iter().enumerate() {
                let mut segments = Vec::new();
                for note in notes {
                    let finish = note
                        .start_tick
                        .checked_add(note.duration_tick)
                        .context("note time overflow")?;
                    if note.start_tick >= end
                        || (finish <= bar.start_tick
                            && !(note.grace && note.start_tick >= bar.start_tick))
                    {
                        continue;
                    }
                    let segment = Segment {
                        note,
                        start: note.start_tick.max(bar.start_tick) - bar.start_tick,
                        end: finish.min(end) - bar.start_tick,
                        tie_stop: note.start_tick < bar.start_tick,
                        tie_start: finish > end,
                    };
                    if !note.grace {
                        if let Some((first, _)) =
                            split_unusual_duration(segment.end - segment.start)
                        {
                            segments.push(Segment {
                                end: segment.start + first,
                                tie_start: true,
                                ..segment
                            });
                            segments.push(Segment {
                                start: segment.start + first,
                                tie_stop: true,
                                ..segment
                            });
                            continue;
                        }
                    }
                    segments.push(segment);
                }
                segments.sort_by_key(|s| (s.start, !s.note.grace, s.note.input_id));
                if !segments.is_empty() {
                    lanes.push((lane, segments));
                }
            }
            let full_length = 1920 * u64::from(bar.numerator) / u64::from(bar.denominator);
            let implicit = if bar.length_tick == full_length {
                ""
            } else {
                " implicit=\"yes\""
            };
            write!(xml, "<measure number=\"{}\"{implicit}>", bar_index + 1)?;
            let previous = bar_index.checked_sub(1).map(|index| &bars[index]);
            if previous.is_none_or(|p| {
                p.key_fifths != bar.key_fifths
                    || p.numerator != bar.numerator
                    || p.denominator != bar.denominator
            }) {
                write!(xml,"<attributes><divisions>480</divisions><key><fifths>{}</fifths></key><time><beats>{}</beats><beat-type>{}</beat-type></time><clef><sign>{}</sign><line>{}</line></clef></attributes>",bar.key_fifths,bar.numerator,bar.denominator,if staff==0 {"G"}else{"F"},if staff==0 {2}else{4})?;
            }
            if lanes.is_empty() {
                write!(
                    xml,
                    "<note><rest/><duration>{}</duration><voice>1</voice></note>",
                    bar.length_tick
                )?;
            }
            for (lane_index, (lane, segments)) in lanes.iter().enumerate() {
                if lane_index > 0 {
                    write!(
                        xml,
                        "<backup><duration>{}</duration></backup>",
                        bar.length_tick
                    )?;
                }
                let mut cursor = 0;
                let mut previous: Option<Segment<'_>> = None;
                for (segment_index, s) in segments.iter().enumerate() {
                    let chord = previous.is_some_and(|p| {
                        p.start == s.start && p.end == s.end && !p.note.grace && !s.note.grace
                    });
                    if !chord && s.start > cursor {
                        write!(
                            xml,
                            "<forward><duration>{}</duration></forward>",
                            s.start - cursor
                        )?;
                    }
                    let pitch = s.note.pitch;
                    let (step, alter) = match pitch % 12 {
                        0 => ('C', 0),
                        1 => ('C', 1),
                        2 => ('D', 0),
                        3 => ('D', 1),
                        4 => ('E', 0),
                        5 => ('F', 0),
                        6 => ('F', 1),
                        7 => ('G', 0),
                        8 => ('G', 1),
                        9 => ('A', 0),
                        10 => ('A', 1),
                        _ => ('B', 0),
                    };
                    xml.push_str("<note>");
                    if chord {
                        xml.push_str("<chord/>");
                    }
                    if s.note.grace {
                        xml.push_str("<grace slash=\"yes\"/>");
                    }
                    write!(xml, "<pitch><step>{step}</step>")?;
                    if alter != 0 {
                        write!(xml, "<alter>{alter}</alter>")?;
                    }
                    write!(
                        xml,
                        "<octave>{}</octave></pitch>",
                        i32::from(pitch) / 12 - 1
                    )?;
                    if !s.note.grace {
                        write!(xml, "<duration>{}</duration>", s.end - s.start)?;
                    }
                    if s.tie_stop {
                        xml.push_str("<tie type=\"stop\"/>");
                    }
                    if s.tie_start {
                        xml.push_str("<tie type=\"start\"/>");
                    }
                    write!(xml, "<voice>{}</voice>", lane + 1)?;
                    if s.note.grace {
                        xml.push_str("<type>eighth</type>");
                    }
                    let written = (!s.note.grace).then(|| written_duration(s.end - s.start));
                    if let Some(value) = written {
                        write!(xml, "<type>{}</type>", value.kind)?;
                        for _ in 0..value.dots {
                            xml.push_str("<dot/>");
                        }
                        if let Some((actual, normal)) = value.ratio {
                            write!(xml, "<time-modification><actual-notes>{actual}</actual-notes><normal-notes>{normal}</normal-notes></time-modification>")?;
                        }
                    }
                    let ratio = written.and_then(|value| value.ratio);
                    let joins = |other: &Segment<'_>, left: bool| {
                        !other.note.grace
                            && ratio.is_some()
                            && written_duration(other.end - other.start).ratio == ratio
                            && other.start / 480 == s.start / 480
                            && if left {
                                other.end == s.start
                                    || (other.start == s.start && other.end == s.end)
                            } else {
                                s.end == other.start
                                    || (other.start == s.start && other.end == s.end)
                            }
                    };
                    let tuplet_start = ratio.is_some()
                        && !segment_index
                            .checked_sub(1)
                            .and_then(|i| segments.get(i))
                            .is_some_and(|other| joins(other, true));
                    let tuplet_stop = ratio.is_some()
                        && !segments
                            .get(segment_index + 1)
                            .is_some_and(|other| joins(other, false));
                    // Beam contiguous notes with the same written value within a beat.
                    let beam_levels = match written.map(|v| v.kind) {
                        Some("eighth") => 1,
                        Some("16th") => 2,
                        Some("32nd") => 3,
                        Some("64th") => 4,
                        Some("128th") => 5,
                        _ => 0,
                    };
                    let is_chord_member = |index: usize| {
                        let current = &segments[index];
                        index
                            .checked_sub(1)
                            .and_then(|i| segments.get(i))
                            .is_some_and(|n| n.start == current.start && n.end == current.end)
                            || segments
                                .get(index + 1)
                                .is_some_and(|n| n.start == current.start && n.end == current.end)
                    };
                    let beam_neighbor = |index: usize, left: bool| {
                        let other = &segments[index];
                        !other.note.grace
                            && !is_chord_member(index)
                            && !is_chord_member(segment_index)
                            && other.note.pitch.abs_diff(s.note.pitch) <= 7
                            && written_duration(other.end - other.start) == written.unwrap()
                            && other.start / 480 == s.start / 480
                            && if left {
                                other.end == s.start
                            } else {
                                s.end == other.start
                            }
                    };
                    // Other active voices can change stem directions mid-beam in musicxml2ly.
                    if beam_levels > 0 && lanes.len() == 1 {
                        let before = segment_index
                            .checked_sub(1)
                            .is_some_and(|i| beam_neighbor(i, true));
                        let after = segment_index + 1 < segments.len()
                            && beam_neighbor(segment_index + 1, false);
                        if before || after {
                            let state = if !before {
                                "begin"
                            } else if after {
                                "continue"
                            } else {
                                "end"
                            };
                            for level in 1..=beam_levels {
                                write!(xml, "<beam number=\"{level}\">{state}</beam>")?;
                            }
                        }
                    }
                    if s.tie_stop || s.tie_start || tuplet_start || tuplet_stop {
                        xml.push_str("<notations>");
                        if s.tie_stop {
                            xml.push_str("<tied type=\"stop\"/>");
                        }
                        if s.tie_start {
                            xml.push_str("<tied type=\"start\"/>");
                        }
                        if tuplet_start {
                            xml.push_str("<tuplet type=\"start\"/>");
                        }
                        if tuplet_stop {
                            xml.push_str("<tuplet type=\"stop\"/>");
                        }
                        xml.push_str("</notations>");
                    }
                    xml.push_str("</note>");
                    cursor = cursor.max(s.end);
                    previous = Some(*s);
                }
                if cursor < bar.length_tick {
                    write!(
                        xml,
                        "<forward><duration>{}</duration></forward>",
                        bar.length_tick - cursor
                    )?;
                }
            }
            xml.push_str(
                "<barline location=\"right\"><bar-style>regular</bar-style></barline></measure>",
            );
        }
        xml.push_str("</part>");
    }
    xml.push_str("</score-partwise>");
    Ok(xml)
}

#[cfg(test)]
#[path = "../../tests/duet/musicxml.rs"]
mod tests;
