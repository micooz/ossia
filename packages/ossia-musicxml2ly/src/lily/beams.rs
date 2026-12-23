use std::collections::HashMap;

use crate::notation::{Beam, Beams};
use crate::stream::{Stream, StreamElement, StreamKind};

type Key = (usize, String);
struct Event<'a> {
    element: &'a StreamElement,
    at: f64,
}

fn collect<'a>(
    stream: &'a Stream,
    at: f64,
    part: usize,
    voice: &str,
    groups: &mut HashMap<Key, Vec<Event<'a>>>,
) {
    let part = if matches!(stream.kind(), StreamKind::Part | StreamKind::PartStaff) {
        stream as *const Stream as usize
    } else {
        part
    };
    let anonymous;
    let voice = if stream.kind() == StreamKind::Voice {
        match stream.id() {
            Some(id) => id,
            None => {
                anonymous = format!("@{:p}", stream);
                &anonymous
            }
        }
    } else {
        voice
    };
    for event in stream.events() {
        let offset = at + event.offset();
        match event.element() {
            StreamElement::Stream(inner) => collect(inner, offset, part, voice, groups),
            e @ (StreamElement::Note(_)
            | StreamElement::Chord(_)
            | StreamElement::Rest(_)
            | StreamElement::Unpitched(_)
            | StreamElement::PercussionChord(_))
                if !e.duration().is_some_and(|d| d.is_grace()) =>
            {
                groups
                    .entry((part, voice.to_string()))
                    .or_default()
                    .push(Event {
                        element: e,
                        at: offset,
                    });
            }
            _ => {}
        }
    }
}

pub(super) fn beams(element: &StreamElement) -> Option<&Beams> {
    match element {
        StreamElement::Note(n) => Some(n.beams()),
        StreamElement::Chord(c) => Some(c.beams()),
        StreamElement::Unpitched(n) => Some(n.written().beams()),
        StreamElement::PercussionChord(c) => Some(c.written().beams()),
        _ => None,
    }
}

pub(super) fn repairs(score: &Stream) -> (HashMap<usize, Beams>, usize) {
    let mut groups = HashMap::new();
    collect(score, 0.0, 0, "", &mut groups);
    let mut output = HashMap::new();
    let mut isolated = 0;
    for events in groups.values_mut() {
        events.sort_by(|a, b| a.at.total_cmp(&b.at));
        for level in (0..8).rev() {
            let mut run: Vec<&Event<'_>> = Vec::new();
            let flush = |run: &mut Vec<&Event<'_>>,
                         output: &mut HashMap<usize, Beams>,
                         isolated: &mut usize| {
                if run.is_empty() {
                    return;
                }
                let len = run.len();
                let first = beams(run[0].element)
                    .and_then(|b| b.beams().get(level))
                    .copied();
                let last = beams(run[len - 1].element)
                    .and_then(|b| b.beams().get(level))
                    .copied();
                if len > 1 && first == Some(Beam::Start) && last == Some(Beam::Stop) {
                    run.clear();
                    return;
                }
                for (i, e) in run.iter().enumerate() {
                    let key = e.element as *const StreamElement as usize;
                    let b = output
                        .entry(key)
                        .or_insert_with(|| beams(e.element).unwrap().clone());
                    if level >= b.beams().len() {
                        continue;
                    }
                    if len == 1 {
                        let _ = b.beams_mut().remove(level);
                        *isolated += 1;
                    } else {
                        b.beams_mut()[level] = if i == 0 {
                            Beam::Start
                        } else if i + 1 == len {
                            Beam::Stop
                        } else {
                            Beam::Continue
                        };
                    }
                }
                run.clear();
            };
            // Preserve complete beams through rests before inferring incomplete runs.
            let mut protected = vec![false; events.len()];
            let mut begin = None;
            for (index, event) in events.iter().enumerate() {
                let kind = beams(event.element)
                    .and_then(|b| b.beams().get(level))
                    .copied();
                if index > 0
                    && (events[index - 1].at + events[index - 1].element.quarter_length()
                        - event.at)
                        .abs()
                        > 1e-7
                {
                    begin = None;
                }
                match kind {
                    Some(Beam::Start) => begin = Some(index),
                    Some(Beam::Stop) => {
                        if let Some(start) = begin.take() {
                            protected[start..=index].fill(true);
                        }
                    }
                    Some(Beam::Continue) => {}
                    _ if matches!(event.element, StreamElement::Rest(_)) => {}
                    _ => begin = None,
                }
            }
            for (index, event) in events.iter().enumerate() {
                if protected[index] {
                    flush(&mut run, &mut output, &mut isolated);
                    continue;
                }
                let kind = beams(event.element)
                    .and_then(|b| b.beams().get(level))
                    .copied();
                if run.last().is_some_and(|last| {
                    (last.at + last.element.quarter_length() - event.at).abs() > 1e-7
                }) {
                    flush(&mut run, &mut output, &mut isolated);
                }
                match kind {
                    Some(Beam::Start) => {
                        flush(&mut run, &mut output, &mut isolated);
                        run.push(event);
                    }
                    Some(Beam::Continue) => run.push(event),
                    Some(Beam::Stop) => {
                        run.push(event);
                        flush(&mut run, &mut output, &mut isolated);
                    }
                    _ => flush(&mut run, &mut output, &mut isolated),
                }
            }
            flush(&mut run, &mut output, &mut isolated);
        }
    }
    (output, isolated)
}

#[cfg(test)]
#[path = "../../tests/lily/beams.rs"]
mod tests;
