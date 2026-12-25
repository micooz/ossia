use super::{
    engraved, matching::Attack, ornaments, repeats::TickOffsets, seconds_at, MidiFile, ScoreIndex,
    ScoreLayout,
};
use crate::SvgObject;
use ossia_types::{PianoTremolo, SampleInstrument};
use std::collections::{BTreeMap, HashMap};

struct Span {
    start: u64,
    length: u64,
    chords: Vec<Vec<u8>>,
    repeats: u64,
    roll_down: Option<bool>,
}

// LilyPond stretches each printed chord to its share of the whole span.
// Its second printed onset is not the second performed stroke.
fn span(
    mark: &SvgObject,
    heads: &HashMap<&str, &SvgObject>,
    ppqn: u64,
    origin: u64,
) -> Option<Span> {
    let (count, subdivision) = mark
        .ornament
        .as_deref()?
        .strip_prefix("tremolo,")?
        .split_once(',')?;
    let mut repeats = count.parse::<u64>().ok()?;
    let mut chords = BTreeMap::<_, Vec<_>>::new();
    let mut duration = None;
    for id in &mark.owners {
        let head = heads.get(id.as_str())?;
        let note = head.note.as_ref()?;
        if note.grace_numerator != 0
            || note.unpitched.is_some()
            || note.pitch.fract() != 0.
            || !(0. ..=127.).contains(&note.pitch)
        {
            return None;
        }
        let timing = head.timing?;
        let length = engraved::moment_ticks(
            timing.duration_numerator.into(),
            timing.duration_denominator,
            ppqn,
        )?;
        if duration.replace(length).is_some_and(|d| d != length) {
            return None;
        }
        chords
            .entry(engraved::tick(note, ppqn, origin)?)
            .or_default()
            .push(note.pitch as u8);
    }
    let (&start, _) = chords.first_key_value()?;
    let width = duration?;
    if chords.len() != if mark.kind == "Beam" { 2 } else { 1 }
        || chords.last_key_value()?.0.checked_sub(start)?
            != width.checked_mul(chords.len() as u64 - 1)?
    {
        return None;
    }
    let length = width.checked_mul(chords.len() as u64)?;
    if repeats == 0 {
        // c4:32 is a single sustained MIDI note, unlike an unfolded repeat.
        if mark.kind != "StemTremolo" {
            return None;
        }
        let pulse = engraved::moment_ticks(1, subdivision.parse().ok()?, ppqn)?;
        if pulse == 0 || length % pulse != 0 {
            return None;
        }
        repeats = length / pulse;
    }
    // Bound synthetic expansion and require at least one MIDI tick per stroke.
    if !(2..=1024).contains(&repeats) || width < repeats {
        return None;
    }
    Some(Span {
        start,
        length,
        chords: chords.into_values().collect(),
        repeats,
        roll_down: None,
    })
}

type Onsets = HashMap<(u64, u8), Option<usize>>;

impl Span {
    fn count(&self) -> u64 {
        self.repeats * self.chords.len() as u64
    }

    fn tick(&self, start: u64, i: u64) -> u64 {
        start + (u128::from(self.length) * u128::from(i) / u128::from(self.count())) as u64
    }

    // A layout may be paired with either unfolded MIDI or the long, printed
    // chords. Accept only a complete pattern from one performer.
    fn strokes(
        &self,
        start: u64,
        onsets: &Onsets,
        notes: &[Attack],
        folded: bool,
    ) -> Option<Vec<(usize, u64)>> {
        let mut part = None;
        let mut result = Vec::new();
        let width = self.length / self.chords.len() as u64;
        for i in 0..self.count() {
            let tick = self.tick(start, i);
            let side = i as usize % self.chords.len();
            let written = start + side as u64 * width;
            for &pitch in &self.chords[side] {
                let key = (if folded { written } else { tick }, pitch);
                let index = onsets.get(&key).copied().flatten()?;
                let (note, _, track, channel) = &notes[index];
                if note.tremolo.is_some()
                    || part
                        .replace((*track, *channel))
                        .is_some_and(|p| p != (*track, *channel))
                {
                    return None;
                }
                if folded
                    && tick != written
                    && onsets.contains_key(&(tick, pitch))
                    && !(tick == start + width
                        && self.chords.len() == 2
                        && self.chords[1].contains(&pitch))
                {
                    return None;
                }
                result.push((index, i));
            }
        }
        Some(result)
    }
}

pub(super) fn apply(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    midi: &MidiFile,
    ppqn: u64,
    visits: &TickOffsets,
    notes: &mut Vec<Attack>,
) {
    let objects = layout
        .pages
        .iter()
        .flat_map(|p| &p.objects)
        .filter(|o| !o.hit_only);
    let marks = objects
        .clone()
        .filter(|o| {
            matches!(o.kind.as_str(), "Beam" | "StemTremolo")
                && o.ornament
                    .as_deref()
                    .is_some_and(|name| name.starts_with("tremolo,"))
        })
        .collect::<Vec<_>>();
    if marks.is_empty() || ornaments::midi_is_articulated(index) {
        return;
    }
    let heads = objects
        .clone()
        .filter(|o| o.note.is_some())
        .filter_map(|o| Some((o.graphic_id.as_deref()?, o)))
        .collect();
    let origin = engraved::midi_origin(index, layout, ppqn);
    let mut onsets = Onsets::new();
    for (i, (note, tick, ..)) in notes.iter().enumerate() {
        if note.instrument == SampleInstrument::Piano && note.unpitched.is_none() {
            // Ambiguous unisons cannot be assigned to a staff safely.
            onsets
                .entry((*tick, note.pitch))
                .and_modify(|v| *v = None)
                .or_insert(Some(i));
        }
    }
    let rolls = objects
        .filter(|o| o.kind == "Arpeggio")
        .flat_map(|o| {
            o.owners
                .iter()
                .map(move |id| (id, o.ornament.as_deref() == Some("down")))
        })
        .collect::<HashMap<_, _>>();
    let mut spans = Vec::new();
    for mark in marks {
        let Some(mut span) = span(mark, &heads, ppqn, origin) else {
            continue;
        };
        span.roll_down = mark.owners.iter().find_map(|id| {
            let head = heads.get(id.as_str())?;
            (engraved::tick(head.note.as_ref()?, ppqn, origin)? == span.start)
                .then(|| rolls.get(id).copied())
                .flatten()
        });
        for chord in &mut span.chords {
            chord.sort_unstable();
        }
        spans.push(span);
    }
    // SVG drawing order is independent of score order.
    let mut performances = spans
        .iter()
        .flat_map(|span| {
            visits
                .at(span.start)
                .iter()
                .filter_map(move |offset| Some((span.start.checked_add(*offset)?, span)))
        })
        .collect::<Vec<_>>();
    performances.sort_by_key(|(start, _)| *start);
    let mut endings = HashMap::new();
    for (start, span) in performances {
        let Some(end) = start.checked_add(span.length) else {
            continue;
        };
        if end > midi.end_tick {
            continue;
        }
        let (strokes, folded) = if let Some(strokes) = span.strokes(start, &onsets, notes, false) {
            (strokes, false)
        } else if let Some(strokes) = span.strokes(start, &onsets, notes, true) {
            let width = span.length / span.chords.len() as u64;
            if strokes
                .iter()
                .take(span.chords.iter().map(Vec::len).sum())
                .any(|&(n, _)| {
                    let (note, tick, ..) = &notes[n];
                    note.start_seconds + note.duration_seconds + super::ONSET_EPSILON_SECONDS
                        < seconds_at(tick + width, ppqn, midi)
                })
            {
                continue;
            }
            (strokes, true)
        } else {
            continue;
        };
        let (_, _, track, channel) = notes[strokes[0].0];
        let continuing = endings.insert((track, channel, &span.chords), end) == Some(start);
        let performance = Performance {
            start,
            span,
            folded,
            continuing,
            strokes,
        };
        performance.realize(notes, midi, ppqn);
    }
}

// Extra resonance cannot cross a pedal lift, even inside one printed beam.
fn pedal_release(midi: &MidiFile, channel: u8, tick: u64, end: u64) -> Option<u64> {
    let pos = midi.sustain.partition_point(|event| event.time <= tick);
    if !midi.sustain[..pos]
        .iter()
        .rev()
        .find(|e| e.channel == channel)?
        .down
    {
        return None;
    }
    Some(
        midi.sustain[pos..]
            .iter()
            .take_while(|e| e.time < end)
            .find(|e| e.channel == channel && !e.down)
            .map_or(end, |e| e.time),
    )
}

struct Performance<'a> {
    start: u64,
    span: &'a Span,
    folded: bool,
    continuing: bool,
    strokes: Vec<(usize, u64)>,
}

impl Performance<'_> {
    fn realize(self, notes: &mut Vec<Attack>, midi: &MidiFile, ppqn: u64) {
        let Self {
            start,
            span,
            folded,
            continuing,
            strokes,
        } = self;
        let end = start + span.length;
        let finish = seconds_at(end, ppqn, midi);
        let peak = strokes
            .iter()
            .filter_map(|&(n, _)| notes[n].0.velocity)
            .max()
            .unwrap_or(80);
        let cycle = span.chords.len() as u64;
        let count = span.count();
        let shared = cycle == 2 && span.chords[0].iter().any(|p| span.chords[1].contains(p));
        let pulse = (finish - seconds_at(start, ppqn, midi)) / count as f64;
        for (index, i) in strokes {
            let stroke = if folded && i >= cycle {
                notes.push(notes[index].clone());
                notes.last_mut().unwrap()
            } else {
                &mut notes[index]
            };
            if folded {
                stroke.1 = span.tick(start, i);
                stroke.0.start_seconds = seconds_at(stroke.1, ppqn, midi);
                stroke.0.duration_seconds =
                    seconds_at(span.tick(start, i + 1), ppqn, midi) - stroke.0.start_seconds;
            }
            let note = &mut stroke.0;
            let velocity = note.velocity.unwrap_or(80);
            // Decorrelate successive sample starts without moving score time.
            let phase = (i as f64 * 0.618034 + f64::from(note.pitch) * 0.414214).fract();

            let opening =
                !continuing && (i == 0 || (i < cycle && !span.chords[0].contains(&note.pitch)));
            if i == 0 && note.ornament_anchor.is_none() {
                if let Some(down) = span.roll_down {
                    let chord = &span.chords[0];
                    let rank = chord.binary_search(&note.pitch).unwrap();
                    let order = if down { chord.len() - 1 - rank } else { rank };
                    let delay = order as f64 * (pulse / chord.len() as f64).min(0.025);
                    note.start_seconds += delay;
                    note.duration_seconds -= delay;
                }
            }
            let release = pedal_release(midi, stroke.3, stroke.1, end);
            let pedal = release.is_some();
            let limit = release.map_or(finish, |tick| seconds_at(tick, ppqn, midi));
            let (envelope, hold) = envelope(opening, shared, pedal, pulse, phase, velocity, peak);
            note.tremolo = Some(envelope);
            note.duration_seconds = note
                .duration_seconds
                .max(hold.min(limit - note.start_seconds));
        }
    }
}

// The initial strike excites the strings. Pedalled strokes and chords sharing
// a key replenish the resonance; separate dry strokes keep their hammer attack.
fn envelope(
    opening: bool,
    shared: bool,
    pedal: bool,
    pulse: f64,
    phase: f64,
    velocity: u8,
    peak: u8,
) -> (PianoTremolo, f64) {
    let density = (0.1 / pulse).min(1.);
    // Restore contrast lost to the sampler's square-root velocity curve.
    // Keep quiet strokes audible even during a large crescendo.
    let dynamic = (f64::from(velocity) / f64::from(peak.max(1)))
        .powi(4)
        .max(0.12);
    let (gain, offset, hold) = if opening {
        (
            if pedal { 0.7 } else { 0.84 },
            0.,
            if pedal || shared { 2. } else { 0.22 },
        )
    } else if shared {
        (0.07 + 0.04 * phase, 0.05 + 0.08 * phase, 0.24)
    } else if pedal {
        (0.18 + 0.1 * phase, 0.05 + 0.14 * phase, 0.46)
    } else {
        (0.74 + 0.14 * phase, 0., 0.2)
    };
    let offset_seconds = offset * density;
    (
        PianoTremolo {
            gain: dynamic * (1. - density * (1. - gain)),
            offset_seconds,
            fade_seconds: offset_seconds.min(0.068),
        },
        hold,
    )
}
