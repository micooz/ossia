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
                    segments.push(Segment {
                        note,
                        start: note.start_tick.max(bar.start_tick) - bar.start_tick,
                        end: finish.min(end) - bar.start_tick,
                        tie_stop: note.start_tick < bar.start_tick,
                        tie_start: finish > end,
                    });
                }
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
                for s in segments {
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
                    if s.tie_stop || s.tie_start {
                        xml.push_str("<notations>");
                        if s.tie_stop {
                            xml.push_str("<tied type=\"stop\"/>");
                        }
                        if s.tie_start {
                            xml.push_str("<tied type=\"start\"/>");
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
