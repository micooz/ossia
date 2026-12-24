use midly::{MetaMessage::Tempo, Smf, Timing, TrackEvent, TrackEventKind::Meta};
use ossia_types::AppError;

/// LilyPond 2.27 applies the first written tempo at tick zero, including
/// negative grace time. Ossia encodes recording silence in 60 BPM ticks.
/// Repair the conductor track before caching so exports and playback agree.
pub(super) fn restore(bytes: &mut Vec<u8>, source: &str) -> Result<(), AppError> {
    let ms = ossia_score::playback_lead_in_ms(source);
    if ms == 0 {
        return Ok(());
    }
    let mut file = Smf::parse(bytes).map_err(|e| AppError::invalid(e.to_string()))?;
    let Timing::Metrical(ppqn) = file.header.timing else {
        return Err(AppError::unsupported("lead-in requires metrical MIDI"));
    };
    let ticks = u64::from(ms) * u64::from(ppqn.as_int()) / 1000;
    let Some(track) = file.tracks.first_mut() else {
        return Err(AppError::invalid("missing MIDI conductor track"));
    };
    let mut remaining = ticks;
    let mut initial: Option<(usize, midly::num::u24)> = None;
    for (i, event) in track.iter().enumerate() {
        let delta = u64::from(event.delta.as_int());
        if delta >= remaining {
            let Some((index, tempo)) = initial else {
                return Ok(());
            };
            // An explicit change exactly at the first beat takes precedence.
            let restore = delta > remaining
                || !track[i..]
                    .iter()
                    .enumerate()
                    .take_while(|(j, e)| *j == 0 || e.delta.as_int() == 0)
                    .any(|(_, e)| matches!(e.kind, Meta(Tempo(_))));
            track[index].kind = Meta(Tempo(1_000_000.into()));
            if restore {
                track[i].delta = ((delta - remaining) as u32).into();
                track.insert(
                    i,
                    TrackEvent {
                        delta: (remaining as u32).into(),
                        kind: Meta(Tempo(tempo)),
                    },
                );
            }
            let mut output = Vec::new();
            file.write_std(&mut output)
                .map_err(|e| AppError::invalid(e.to_string()))?;
            *bytes = output;
            return Ok(());
        }
        remaining -= delta;
        if let Meta(Tempo(tempo)) = event.kind {
            if remaining != ticks || initial.is_some() || tempo.as_int() == 1_000_000 {
                return Ok(());
            }
            initial = Some((i, tempo));
        }
    }
    Ok(())
}
