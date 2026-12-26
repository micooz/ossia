use super::{engraved, repeats::Visits, seconds_at, Fermatas};
use crate::{MidiFile, ScoreIndex, ScoreLayout};
use ossia_types::{PlaybackNote, PlaybackNoteGroup, PlaybackSystemSpan};
use std::collections::{BTreeMap, HashMap};

/// A linear change in seconds per beat. Integrate it once for each endpoint,
/// including notes which cross either boundary of the ramp.
struct Ramp {
    start: f64,
    length: f64,
    change: f64,
    accumulated: f64,
}

#[derive(Default)]
pub(super) struct Clock {
    pub(super) fermatas: Fermatas,
    ramps: Vec<Ramp>,
}

fn direction(source: &str) -> Option<f64> {
    let mut words = String::new();
    for token in crate::tokenize(source) {
        match token.raw.as_str() {
            "^" | "_" | "-" | "{" | "}" | r"\tempo" | r"\markup" | r"\italic" | r"\bold"
            | r"\small" => continue,
            _ => words.push_str(token.raw.trim_matches('"')),
        }
    }
    match words
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "rit" | "ritardando" | "rall" | "rallentando" => Some(0.22),
        "accel" | "accelerando" => Some(-0.15),
        "a tempo" | "atempo" => Some(0.),
        _ => None,
    }
}

impl Clock {
    pub(super) fn new(
        index: &ScoreIndex,
        layout: &ScoreLayout,
        midi: &MidiFile,
        ppqn: u64,
        visits: Option<&Visits>,
        fermatas: Fermatas,
    ) -> Self {
        let mut clock = Self {
            fermatas,
            ramps: Vec::new(),
        };
        let objects = layout
            .pages
            .iter()
            .flat_map(|p| &p.objects)
            .filter(|o| !o.hit_only);
        let marks = objects.clone().filter_map(|o| {
            if !matches!(o.kind.as_str(), "TextScript" | "MetronomeMark") {
                return None;
            }
            let span = o.span?;
            Some((
                o,
                span,
                direction(index.source().get(span.byte_start..span.byte_end)?)?,
            ))
        });
        if marks.clone().next().is_none() {
            return clock;
        }
        let origin = engraved::midi_origin(index, layout, ppqn);
        let mut heads = HashMap::new();
        let mut positions = BTreeMap::new();
        for object in objects {
            if !matches!(
                object.kind.as_str(),
                "NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest"
            ) {
                continue;
            }
            let Some(t) = object.timing else { continue };
            let Some(tick) = engraved::onset_tick(t.numerator, t.denominator, ppqn, origin) else {
                continue;
            };
            if let Some(id) = object.graphic_id.as_ref() {
                heads.insert(id, tick);
            }
            if let Some(span) = object.span {
                positions.insert(span.byte_start, tick);
            }
        }
        let mut changes = BTreeMap::new();
        for (o, span, change) in marks {
            let tick = if o.kind == "MetronomeMark" {
                // Standalone tempo commands have no owning graphic.
                positions
                    .range(span.byte_end..)
                    .next()
                    .and_then(|(&pos, &tick)| {
                        index
                            .source()
                            .get(span.byte_end..pos)?
                            .trim()
                            .trim_end_matches('<')
                            .is_empty()
                            .then_some(tick)
                    })
            } else {
                o.owners.iter().find_map(|owner| heads.get(owner).copied())
            };
            let Some(tick) = tick else { continue };
            for &offset in visits.map_or(&[0][..], |v| v.offsets.at(tick)) {
                changes.insert(tick + offset, change);
            }
        }
        let mut marks = changes.into_iter().peekable();
        let mut accumulated = 0.;
        while let Some((tick, change)) = marks.next() {
            if change == 0. {
                continue;
            }
            // An explicit return can span multiple bars. Limit only unbounded
            // directions to four quarters. Leave MIDI automation untouched.
            let end = marks
                .peek()
                .map_or(midi.end_tick.min(tick + 4 * ppqn), |m| m.0);
            let next = midi.tempos.partition_point(|tempo| tempo.tick <= tick);
            if midi.tempos.get(next).is_some_and(|tempo| tempo.tick < end) {
                continue;
            }
            let start = seconds_at(tick, ppqn, midi);
            let length = seconds_at(end, ppqn, midi) - start;
            if length <= 0. {
                continue;
            }
            clock.ramps.push(Ramp {
                start,
                length,
                change,
                accumulated,
            });
            accumulated += 0.5 * length * change;
        }
        clock
    }

    fn ramp(&self, seconds: f64) -> Option<&Ramp> {
        self.ramps[..self.ramps.partition_point(|r| r.start <= seconds)].last()
    }

    pub(super) fn stretch(&self, seconds: f64) -> f64 {
        self.ramp(seconds)
            .filter(|r| seconds - r.start < r.length)
            .map_or(1., |r| 1. + r.change * (seconds - r.start) / r.length)
    }

    fn offset_at(&self, seconds: f64) -> f64 {
        self.fermatas.offset_at(seconds)
            + self.ramp(seconds).map_or(0., |r| {
                let elapsed = (seconds - r.start).min(r.length);
                r.accumulated + 0.5 * r.change * elapsed * elapsed / r.length
            })
    }

    pub(super) fn time(&self, seconds: f64) -> f64 {
        seconds + self.offset_at(seconds)
    }

    pub(super) fn end(&self) -> Option<f64> {
        self.fermatas.end().map(|t| self.time(t))
    }

    pub(super) fn apply(
        &self,
        notes: &mut [PlaybackNote],
        groups: &mut [PlaybackNoteGroup],
        systems: &mut [PlaybackSystemSpan],
    ) {
        if self.ramps.is_empty() && self.fermatas.end().is_none() {
            return;
        }
        let apply_interval = |start: &mut f64, duration: Option<&mut f64>| {
            let offset = self.offset_at(*start);
            if let Some(duration) = duration {
                *duration += self.offset_at(*start + *duration) - offset;
            }
            *start += offset;
        };
        for note in notes {
            apply_interval(&mut note.start_seconds, Some(&mut note.duration_seconds));
        }
        for group in groups {
            if let Some(start) = group.start_seconds.as_mut() {
                apply_interval(start, group.duration_seconds.as_mut());
            }
            if let Some(playhead) = group.playhead_seconds.as_mut() {
                *playhead = self.time(*playhead);
            }
        }
        for span in systems {
            span.start_seconds = self.time(span.start_seconds);
            span.end_seconds = self.time(span.end_seconds);
        }
    }
}
