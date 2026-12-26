//! Score-only seating and sympathetic strings. Keep aligned with playbackSounds.ts.
use ossia_types::{PlaybackNote, SampleInstrument};
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, Default)]
pub(super) struct Stage {
    pub pan: f32,
    pub players: usize,
    pub string: Option<(f64, f64)>,
}

fn seat(n: &PlaybackNote) -> (u8, &str, &str) {
    let key = n.instrument.catalog_key();
    let section = match key {
        "violin" | "viola" | "guitar" | "harp" => 0,
        "cello" | "contrabass" | "bassoon" | "tuba" => 2,
        _ => 1,
    };
    (section, key, &n.part_id)
}

pub(super) fn arrange(
    notes: &[PlaybackNote],
    catalog: &super::Catalog,
    excerpt: bool,
) -> Vec<Stage> {
    let seated = |n: &PlaybackNote| {
        !(n.instrument.is_keyed()
            || (excerpt
                && n.start_seconds < 0.
                && catalog
                    .instruments
                    .get(n.instrument.catalog_key())
                    .is_some_and(|bank| bank.one_shot)))
    };
    let players: BTreeSet<_> = notes.iter().filter(|n| seated(n)).map(seat).collect();
    let count = players.len();
    let seats: HashMap<_, _> = players
        .into_iter()
        .enumerate()
        .map(|(i, key)| (key, i))
        .collect();
    let mut held = HashMap::<&str, HashMap<u8, f64>>::new();
    let mut stages = Vec::with_capacity(notes.len());
    // Consider only earlier attacks, independent of order within a chord.
    for chord in notes.chunk_by(|a, b| a.start_seconds == b.start_seconds) {
        for note in chord {
            let mut stage = Stage::default();
            if count > 1 && seated(note) {
                stage.players = count;
                stage.pan = 0.22 * (2. * seats[&seat(note)] as f32 / (count - 1) as f32 - 1.);
            }
            if note.instrument == SampleInstrument::Piano {
                let keys = held.entry(&note.part_id).or_default();
                // Shared partials of open strings, preferring the fundamental.
                for (offset, partial) in
                    [(12, 1.), (19, 1.), (24, 1.), (-12, 2.), (7, 2.), (-7, 3.)]
                {
                    let Some(pitch) = note.pitch.checked_add_signed(-offset) else {
                        continue;
                    };
                    let Some(&end) = keys.get(&pitch) else {
                        continue;
                    };
                    let time =
                        end - note.start_seconds - note.piano_delay_seconds.unwrap_or_default();
                    let hz = 440. * 2f64.powf((f64::from(note.pitch) - 69.) / 12.) * partial;
                    if time >= 0.08 && (80. ..=2000.).contains(&hz) {
                        stage.string = Some((hz, time.min(0.32)));
                        break;
                    }
                }
            }
            stages.push(stage);
        }
        for n in chord
            .iter()
            .filter(|n| n.instrument == SampleInstrument::Piano)
        {
            let end = n.start_seconds.max(0.) + n.sounding_duration_seconds();
            let key = held
                .entry(&n.part_id)
                .or_default()
                .entry(n.pitch)
                .or_default();
            *key = key.max(end);
        }
    }
    stages
}
