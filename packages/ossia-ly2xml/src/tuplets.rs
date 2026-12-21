use crate::events::{ticks, Event, RawTuplet, Tick};
use crate::notes::Voice;
use crate::write::Xml;
use crate::{invalid_events, Result};
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug)]
pub(super) enum Bracket {
    Start {
        level: usize,
        actual: u32,
        normal: u32,
        placement: i8,
    },
    Stop(usize),
}

impl Bracket {
    pub fn write(self, xml: &mut Xml) -> Result<()> {
        let (kind, level, placement) = match self {
            Self::Start {
                level, placement, ..
            } => ("start", level, placement),
            Self::Stop(level) => ("stop", level, 0),
        };
        let number = level.to_string();
        let mut attrs = vec![("type", kind)];
        if level != 0 {
            attrs.push(("number", &number));
        }
        if placement == 1 {
            attrs.push(("placement", "above"));
        } else if placement == -1 {
            attrs.push(("placement", "below"));
        }
        if let Self::Start { actual, normal, .. } = self {
            if level == 0 {
                return xml.empty("tuplet", &attrs);
            }
            xml.start("tuplet", &attrs)?;
            for (tag, value) in [("tuplet-actual", actual), ("tuplet-normal", normal)] {
                xml.start(tag, &[])?;
                xml.value("tuplet-number", value)?;
                xml.end(tag)?;
            }
            xml.end("tuplet")
        } else {
            xml.empty("tuplet", &attrs)
        }
    }
}

// Metered brackets use whole-note time, including when LilyPond reports
// their boundaries during a grace timestep. Keep bracket ratios independent
// from the cumulative time-modification of each enclosed note.
pub(super) fn attach(
    voice: &mut Voice,
    events: &[&Event],
    scale: Tick,
    source: &str,
) -> Result<()> {
    let mut spans = Vec::new();
    let mut ends = Vec::new();
    for &e in events {
        match e.kind.as_str() {
            "tuplet" => {
                let RawTuplet(normal, actual, length, placement) = e.fields()?;
                let length = ticks(length, scale)?;
                if normal == 0 || actual == 0 || length <= 0 {
                    return Err(invalid_events());
                }
                let end = e.time.checked_add(length).ok_or_else(invalid_events)?;
                spans.push((e, end, actual, normal, placement));
            }
            "tuplet-end" => ends.push(e.time),
            _ => {}
        }
    }
    if spans.is_empty() && ends.is_empty() {
        return Ok(());
    }
    let mut expected: Vec<_> = spans.iter().map(|s| s.1).collect();
    expected.sort_unstable();
    ends.sort_unstable();
    if ends != expected {
        return Err(crate::unsupported(
            source,
            &[],
            "an inconsistent tuplet end",
        ));
    }
    spans.sort_by_key(|(e, end, ..)| (e.time, Reverse(*end)));
    let mut stack = Vec::new();
    for (i, &(event, end, actual, normal, placement)) in spans.iter().enumerate() {
        while stack.last().is_some_and(|&until| until <= event.time) {
            stack.pop();
        }
        if stack.last().is_some_and(|&until| end > until) {
            return Err(event.fail(source, "overlapping tuplets"));
        }
        if stack.len() >= 16 {
            return Err(event.fail(source, "more than sixteen nested tuplets"));
        }
        stack.push(end);
        let nested = stack.len() > 1 || spans.get(i + 1).is_some_and(|s| s.0.time < end);
        let level = if nested { stack.len() } else { 0 };
        let mut group = voice.notes.range_mut(event.time..end).peekable();
        let mut first = true;
        while let Some((&at, note)) = group.next() {
            if at.checked_add(note.duration).ok_or_else(invalid_events)? > end || note.measure_rest
            {
                return Err(event.fail(source, "a note crossing a tuplet boundary"));
            }
            let (a, n) = note.tuplet.unwrap_or((1, 1));
            let overflow = || event.fail(source, "this combined tuplet ratio");
            note.tuplet = Some((
                a.checked_mul(actual).ok_or_else(overflow)?,
                n.checked_mul(normal).ok_or_else(overflow)?,
            ));
            if first {
                note.tuplet_start.push(Bracket::Start {
                    level,
                    actual,
                    normal,
                    placement,
                });
                first = false;
            }
            if group.peek().is_none() {
                note.tuplet_stop.push(Bracket::Stop(level));
            }
        }
        if first {
            return Err(event.fail(source, "a tuplet without notes or rests"));
        }
    }
    Ok(())
}
