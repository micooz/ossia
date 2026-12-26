use crate::{MidiFile, ScoreIndex, ScoreLayout, SelectionGeometry};
use ossia_types::{AppError, ContentHash, ErrorCode, MeasureRange, PlaybackNote, ScorePlayback};
use std::ops::Range;

mod auto_pedal;
mod balance;
mod clock;
mod columns;
mod dynamics;
mod engraved;
mod expression;
mod fallback;
mod fermatas;
mod geometry;
mod graces;
mod groups;
mod matching;
mod ornaments;
mod parts;
mod pedal;
mod repeats;
mod source;
mod systems;
mod timing;
mod tremolo;

use clock::Clock;
use fermatas::Fermatas;
use groups::{note_groups, NoteGroupBuild};
use systems::system_spans;
pub use timing::playback_lead_in_ms;
use timing::{ppqn, seconds_at};

const ONSET_EPSILON_SECONDS: f64 = 0.001;

#[derive(Debug, Clone)]
struct SourcePlaybackMember {
    span: ossia_types::SourceSpan,
    pitch: u8,
}

#[derive(Debug, Clone)]
struct SourcePlaybackEvent {
    span: ossia_types::SourceSpan,
    staff_index: usize,
    voice: String,
    kind: crate::PitchEventKind,
    pitches: Vec<u8>,
    members: Vec<SourcePlaybackMember>,
    measure_start: Option<u32>,
    measure_end: Option<u32>,
    muted: bool,
}

#[derive(Debug, Clone)]
struct MidiCluster {
    start_tick: u64,
    duration_tick: u64,
    pitches: Vec<u8>,
    measure: Option<u32>,
    track: usize,
    channel: u8,
}

#[derive(Debug, Clone, Copy)]
struct MeasureTime {
    start_tick: u64,
    end_tick: u64,
    signature: usize,
    measure: u32,
    start_seconds: f64,
    end_seconds: f64,
}

fn unsupported(message: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::UnsupportedSource, message)
}

/// Full playback and excerpt clipping must apply the same holds on every pass.
struct PerformanceTiming {
    last_tick: u64,
    pickup: Option<crate::FirstMeasure>,
    times: Vec<MeasureTime>,
    visits: Option<repeats::Visits>,
    clock: Clock,
}

impl PerformanceTiming {
    fn new(index: &ScoreIndex, layout: &ScoreLayout, midi: &MidiFile, ppqn: u64) -> Self {
        let mut fermatas = Fermatas::from_layout(index, layout, midi, ppqn, &Default::default());
        let last_tick = midi
            .tracks
            .iter()
            .flat_map(|track| &track.notes)
            .map(|note| note.time + note.playback_duration().unwrap_or(0))
            .chain([fermatas.last_release_tick])
            .max()
            .unwrap_or(0);
        let pickup = timing::first_measure(
            index.source(),
            midi,
            ppqn,
            engraved::midi_origin(index, layout, ppqn),
        );
        let times = timing::measure_times(midi, ppqn, last_tick, pickup).unwrap_or_default();
        let visits = repeats::Visits::new(index, layout, midi, &times, ppqn);
        if let Some(visits) = &visits {
            if fermatas.last_release_tick > 0 {
                fermatas = Fermatas::from_layout(index, layout, midi, ppqn, &visits.offsets);
            }
        }
        Self {
            last_tick,
            pickup,
            times,
            clock: Clock::new(index, layout, midi, ppqn, visits.as_ref(), fermatas),
            visits,
        }
    }
}

/// Expand only verified folded performances. Keep original MIDI bytes when
/// no written jumps are needed, including MIDI already unfolded by LilyPond.
pub fn expand_midi_repeats(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    bytes: Vec<u8>,
) -> Result<Vec<u8>, AppError> {
    if index.source_hash != layout.source_hash {
        return Err(AppError::new(
            ErrorCode::StaleSelection,
            "MIDI layout belongs to another source",
        ));
    }
    if !index.source().contains(r"\repeat") {
        return Ok(bytes);
    }
    let midi = crate::parse_midi(&bytes)?;
    let ppqn = ppqn(&midi)?;
    let timing = PerformanceTiming::new(index, layout, &midi, ppqn);
    if timing.visits.is_some() {
        return Ok(bytes);
    }
    let irregular = timing.times.is_empty();
    let (spans, times) = if irregular {
        let geometry = crate::selection_geometry(index, layout)?;
        let Some((spans, mut times)) =
            repeats::practice_grid(index, layout, &geometry.pages, &midi, ppqn, None)
        else {
            return Ok(bytes);
        };
        merge_meter_changes(&mut times);
        (spans, times)
    } else {
        let spans = system_spans(
            layout,
            &midi,
            ppqn,
            timing.last_tick,
            &timing.times,
            crate::is_jianpu_source(index.source()),
        );
        (spans, timing.times)
    };
    let Some(runs) = repeats::tick_runs(
        index,
        layout,
        &times,
        ppqn,
        &spans,
        midi.end_tick,
        irregular,
    ) else {
        return Ok(bytes);
    };
    crate::midi::repeat_runs(&bytes, &runs)
}

// Meter changes within a printed bar split beat timing but do not create
// new repeat boundaries.
fn merge_meter_changes(times: &mut Vec<MeasureTime>) {
    times.dedup_by(|later, first| {
        if later.measure != first.measure {
            return false;
        }
        first.end_tick = later.end_tick;
        first.end_seconds = later.end_seconds;
        true
    });
}

/// Resolve MIDI measure boundaries in the expressive playback timeline.
pub fn playback_measure_bounds(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    midi: &MidiFile,
    range: MeasureRange,
) -> Result<Range<f64>, AppError> {
    let ppqn = ppqn(midi)?;
    let timeline = PerformanceTiming::new(index, layout, midi, ppqn);
    let first = timeline.pickup;
    let bounds = crate::measure_bounds_with_pickup(midi, range, first)?;
    let lead = first.map_or(0, |m| m.lead_in);
    let clock = timeline.clock;
    let time = |tick: u64| {
        let shifted = if tick == 0 {
            tick
        } else {
            tick.checked_add(clock.fermatas.origin_tick.saturating_sub(lead))
                .ok_or_else(|| unsupported("playback measure range overflow"))?
        };
        Ok::<_, AppError>(clock.time(seconds_at(shifted, ppqn, midi)))
    };
    Ok(time(bounds.start_tick)?..time(bounds.end_tick)?)
}

/// Build playback data from one immutable score render.
pub fn build_playback(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    midi: &MidiFile,
    render_key: ContentHash,
) -> Result<ScorePlayback, AppError> {
    let geometry = crate::selection_geometry(index, layout)?;
    build_playback_with_geometry(index, layout, &geometry, midi, render_key)
}

/// Reuse selection geometry computed from this same immutable layout.
pub fn build_playback_with_geometry(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    geometry: &SelectionGeometry,
    midi: &MidiFile,
    render_key: ContentHash,
) -> Result<ScorePlayback, AppError> {
    build_timeline(index, layout, geometry, midi, render_key, true)
}

/// Keep the original MIDI clock when clipping a printed measure range.
pub fn build_excerpt_playback(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    midi: &MidiFile,
    render_key: ContentHash,
) -> Result<ScorePlayback, AppError> {
    let geometry = crate::selection_geometry(index, layout)?;
    build_timeline(index, layout, &geometry, midi, render_key, false)
}

fn build_timeline(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    geometry: &SelectionGeometry,
    midi: &MidiFile,
    render_key: ContentHash,
    expand_repeats: bool,
) -> Result<ScorePlayback, AppError> {
    if index.source_hash != layout.source_hash || index.source_hash != geometry.source_hash {
        return Err(AppError::new(
            ErrorCode::StaleSelection,
            "playback layout or geometry belongs to another source",
        ));
    }
    let ppqn = ppqn(midi)?;
    let timeline = PerformanceTiming::new(index, layout, midi, ppqn);
    let programs = crate::instruments::ProgramTimeline::new(midi);
    let mut notes = Vec::new();
    for (track_index, track) in midi.tracks.iter().enumerate() {
        for (order, note) in track.notes.iter().enumerate() {
            let duration = note
                .playback_duration()
                .ok_or_else(|| unsupported("playback requires note-off timing"))?;
            notes.push((
                PlaybackNote {
                    expression: None,
                    piano_delay_seconds: None,
                    piano_balance_gain: None,
                    piano_sustain_seconds: None,
                    unpitched: note.unpitched(),
                    velocity: Some(note.velocity),
                    pitch: note.note,
                    start_seconds: seconds_at(note.time, ppqn, midi),
                    duration_seconds: seconds_at(note.time + duration, ppqn, midi)
                        - seconds_at(note.time, ppqn, midi),
                    part_id: format!("{track_index}:{}", note.channel),
                    tremolo: None,
                    ornament_anchor: None,
                    // Resolve the bank once the performer is linked to a written part.
                    instrument: Default::default(),
                },
                note.time,
                track_index,
                note.channel,
                // Capture the program before pitch sorting reorders simultaneous attacks.
                programs.for_note(track_index, order, note),
            ));
        }
    }
    // Keep source order for simultaneous program changes until part metadata is assigned.
    notes.sort_by_key(|(_, tick, ..)| *tick);
    let pages = &geometry.pages;
    let (build, mut systems) = if let Some(visits) = &timeline.visits {
        visits.map(index, layout, pages, midi, &timeline.times, ppqn)?
    } else {
        let systems = system_spans(
            layout,
            midi,
            ppqn,
            timeline.last_tick,
            &timeline.times,
            crate::is_jianpu_source(index.source()),
        );
        let build = note_groups(index, layout, pages, midi, &programs, ppqn, &systems)?;
        let systems =
            systems::refine_system_spans(layout, &build.groups, &build.element_positions, systems);
        (build, systems)
    };
    let NoteGroupBuild {
        mut groups,
        muted_notes,
        ..
    } = build;
    let mut practice_times = Vec::new();
    if timeline.times.is_empty() || (timeline.visits.is_some() && systems.is_empty()) {
        (systems, practice_times) =
            repeats::practice_grid(index, layout, pages, midi, ppqn, timeline.visits.as_ref())
                .unwrap_or_default();
    }
    // A repeat jump can split a beat grid without resetting the meter.
    let beat_times = if timeline.times.is_empty() {
        &practice_times
    } else {
        &timeline.times
    };
    let mut beats = timing::beats(beat_times, midi, ppqn, timeline.pickup, &timeline.clock);
    notes.retain(|(note, tick, track, channel, _)| {
        !muted_notes.iter().any(|muted| {
            note.pitch == muted.pitch
                && tick == &muted.tick
                && track == &muted.track
                && channel == &muted.channel
        })
    });
    let parts = parts::assign_parts(index, midi, &mut notes, &mut groups);
    let mut notes: Vec<_> = notes
        .into_iter()
        .map(|(note, tick, track, channel, _)| (note, tick, track, channel))
        .collect();
    let mut grace_times = std::collections::HashMap::new();
    let identity = repeats::TickOffsets::default();
    let offsets = timeline
        .visits
        .as_ref()
        .map_or(&identity, |visits| &visits.offsets);
    let (ornaments, has_graces) = ornaments::collect(index, layout);
    let piano_balance = index.staves.len() == 2
        && parts.len() == 1
        && parts[0].midi_program.is_none_or(|p| p <= 3)
        && index.staves[0].piano_group.is_some()
        && index.staves[0].piano_group == index.staves[1].piano_group;
    let piano_dynamics = piano_balance
        || index.staves.iter().any(|s| s.piano_group.is_some())
            && layout
                .pages
                .iter()
                .flat_map(|p| &p.objects)
                .any(|o| o.kind == "DynamicText");
    let expression = piano_balance
        || index.source().contains(r"\markup")
        || index.source().contains("_\"")
        || index.source().contains("^\"")
        || index.source().contains("-\"")
        || notes
            .iter()
            .any(|(n, ..)| n.instrument.legato_seconds() > 0.);
    let has_unpitched = notes.iter().any(|(note, ..)| note.unpitched.is_some());
    if !pages.is_empty()
        && !groups.is_empty()
        && !notes.is_empty()
        && (expression || piano_dynamics || has_unpitched || has_graces || !ornaments.is_empty())
    {
        let mut attacks = matching::head_attacks(
            layout,
            pages,
            &groups,
            &notes,
            ppqn,
            engraved::midi_origin(index, layout, ppqn),
            offsets,
        );
        if piano_dynamics {
            dynamics::apply(
                index,
                &attacks,
                &mut notes,
                if piano_balance { &timeline.times } else { &[] },
            );
        }
        if expression {
            expression::apply(
                index,
                &attacks,
                &groups,
                &mut notes,
                ppqn,
                piano_balance
                    && midi
                        .tempos
                        .windows(2)
                        .all(|w| w[0].microseconds_per_quarter == w[1].microseconds_per_quarter),
            );
        }
        if has_unpitched {
            // Recover the written technique, then exclude percussion from melodic ornaments.
            for visits in attacks.values_mut() {
                visits.retain(|_, head| {
                    let Some(sound) = head.head.note.as_ref().and_then(|n| n.unpitched.as_ref())
                    else {
                        return true;
                    };
                    notes[head.attack].0.unpitched = Some(sound.clone());
                    false
                });
            }
        }
        if has_graces {
            grace_times = graces::realize(layout, &attacks, midi, ppqn, &mut groups, &mut notes);
        }
        if !ornaments.is_empty() {
            notes = ornaments::expand(ornaments, &attacks, midi, ppqn, notes);
        }
    }
    pedal::apply(&mut notes, midi, ppqn);
    tremolo::apply(index, layout, midi, ppqn, offsets, &mut notes);
    let mut notes: Vec<_> = notes
        .into_iter()
        .map(|(mut note, ..)| {
            if note.ornament_anchor.is_some() || note.tremolo.is_some() {
                note.piano_delay_seconds = None;
            }
            note
        })
        .collect();
    timeline.clock.apply(&mut notes, &mut groups, &mut systems);
    notes.sort_by(|a, b| {
        a.start_seconds
            .total_cmp(&b.start_seconds)
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.part_id.cmp(&b.part_id))
            .then_with(|| a.ornament_anchor.cmp(&b.ornament_anchor))
    });
    notes.dedup_by(|left, right| {
        left.part_id == right.part_id
            && left.pitch == right.pitch
            && left.ornament_anchor == right.ornament_anchor
            && (left.start_seconds - right.start_seconds).abs() <= ONSET_EPSILON_SECONDS
            && (left.duration_seconds - right.duration_seconds).abs() <= ONSET_EPSILON_SECONDS
    });
    let duration_seconds =
        notes
            .iter()
            .map(|note| note.start_seconds + note.duration_seconds)
            .chain(systems.iter().map(|span| span.end_seconds))
            .chain(groups.iter().filter_map(|group| {
                Some(group.start_seconds? + group.duration_seconds.unwrap_or(0.))
            }))
            .chain(timeline.clock.end())
            .fold(0.0, f64::max);
    beats.retain(|beat| beat.start_seconds < duration_seconds);
    let mut columns = columns::build(
        layout,
        pages,
        midi,
        ppqn,
        engraved::midi_origin(index, layout, ppqn),
        &timeline,
        &grace_times,
    );
    columns.retain(|column| column.start_seconds < duration_seconds);
    let mut playback = ScorePlayback {
        columns: (!columns.is_empty()).then_some(columns),
        beats: (!beats.is_empty()).then_some(beats),
        render_key,
        source_hash: index.source_hash.clone(),
        duration_seconds,
        parts,
        notes,
        groups,
        systems,
    };
    if expand_repeats && timeline.visits.is_none() && index.source().contains(r"\repeat") {
        let irregular = timeline.times.is_empty();
        let times = if irregular {
            merge_meter_changes(&mut practice_times);
            &practice_times
        } else {
            &timeline.times
        };
        repeats::expand(
            index,
            layout,
            times,
            ppqn,
            &timeline.clock,
            &mut playback,
            irregular,
        );
    }
    auto_pedal::apply(index, layout, pages, midi, &mut playback);
    Ok(playback)
}
