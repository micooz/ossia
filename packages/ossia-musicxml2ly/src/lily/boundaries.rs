//! Keep simultaneous staves at the same musical moment across barlines.
use super::*;

fn key(bar: &Stream) -> usize {
    bar as *const Stream as usize
}

pub(super) fn opening_break(element: &StreamElement) -> Option<&'static str> {
    use crate::layout::Layout;
    match element {
        StreamElement::Layout(Layout::System(_)) => Some("\\break"),
        StreamElement::Layout(Layout::Page(_)) => Some("\\pageBreak"),
        _ => None,
    }
}

type Row<'a> = Vec<(FloatType, &'a Stream)>;

pub(super) fn before_grace(element: &StreamElement) -> bool {
    if let StreamElement::TimeSignature(meter) = element {
        return !meter.hidden()
            && !meter
                .symbol()
                .is_some_and(|symbol| symbol.starts_with("senza:"));
    }
    matches!(
        element,
        StreamElement::Clef(_) | StreamElement::Key(_) | StreamElement::KeySignature(_)
    ) || opening_break(element).is_some()
}

impl<'a> Converter<'a> {
    // Give the parallel directions voice the same negative grace moment as
    // the notes. Keep expressions and dynamics on the principal attack.
    pub(super) fn append_grace_directions(
        &mut self,
        bar: &'a Stream,
        at: FloatType,
    ) -> Result<bool> {
        let Some(length) = self
            .direction_graces
            .get(&(key(bar), at.to_bits()))
            .copied()
        else {
            return Ok(false);
        };
        let open = self.embedded("\\grace { ");
        self.append_to_context(open)?;
        for event in bar.events() {
            if event.offset() == at && before_grace(event.element()) {
                // Only the printed signature moves. Changing Timing here would
                // put the MIDI meter event before the actual bar boundary.
                if let StreamElement::TimeSignature(meter) = event.element() {
                    let signature = self.embedded(format!(
                        "{}\\set Staff.timeSignature = {} ",
                        alternate_meter::override_text(meter),
                        meter_value(meter)
                    ));
                    self.append_to_context(signature)?;
                } else {
                    self.append_element(event.element())?;
                }
            }
        }
        let close = self.embedded(format!("s{} }} ", scaled_duration(length)?));
        self.append_to_context(close)?;
        Ok(true)
    }

    pub(super) fn prepare_boundaries(&mut self, score: &Stream) {
        let parts = score.parts();
        let rows: Vec<Row> = parts
            .iter()
            .map(|part| {
                part.events()
                    .iter()
                    .filter_map(|event| match event.element() {
                        StreamElement::Stream(bar) if bar.kind() == StreamKind::Measure => {
                            Some((event.offset(), bar.as_ref()))
                        }
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        self.share_endings(&rows);
        // LilyPond schedules leading graces before the main beat. A forced
        // regular bar on that beat splits off the grace or masks a repeat.
        let mut openings = HashMap::new();
        let mut longest = HashMap::new();
        for row in &rows {
            let mut previous = None;
            for &(offset, bar) in row {
                let mut leading: FloatType = 0.0;
                for (at, note) in bar.leaves() {
                    let Some(group) = self
                        .grace_padding
                        .get(&(note as *const StreamElement as usize))
                    else {
                        continue;
                    };
                    if note
                        .duration()
                        .and_then(Duration::grace)
                        .is_some_and(|grace| grace.after_previous() == Some(true))
                    {
                        continue;
                    }
                    let duration = longest
                        .entry((offset.to_bits(), at.to_bits()))
                        .or_insert(0.0_f64);
                    *duration = duration.max(group.remaining);
                    if at == 0.0 {
                        leading = leading.max(group.remaining);
                    }
                }
                openings
                    .entry(offset.to_bits())
                    .or_insert_with(Vec::new)
                    .push((previous, bar, leading));
                previous = Some(key(bar));
            }
        }
        for (offset, group) in openings {
            let repeat = group.iter().any(|(_, bar, _)| {
                self.repeat_starts.contains_key(&key(bar))
                    || self.open_repeat_barlines.contains(&key(bar))
            });
            let leading = longest.get(&(offset, 0)).copied().unwrap_or_default();
            for (previous, bar, length) in group {
                if (repeat || leading > 0.0)
                    && let Some(previous) = previous
                {
                    self.automatic_bars.insert(previous);
                }
                // A parallel skip aligns the repeat even on a staff without
                // signatures or graces of its own.
                if repeat && length < leading {
                    self.direction_graces.insert((key(bar), 0), leading);
                }
                for event in bar.events() {
                    let at = event.offset().to_bits();
                    if before_grace(event.element())
                        && !(self.ignore_page_layout && opening_break(event.element()).is_some())
                        && let Some(&duration) = longest.get(&(offset, at))
                    {
                        self.direction_graces.insert((key(bar), at), duration);
                    }
                }
            }
        }
    }

    fn share_endings(&mut self, rows: &[Row<'_>]) {
        let marked: Vec<_> = rows
            .iter()
            .filter(|row| row.iter().any(|(_, bar)| bar.ending().is_some()))
            .collect();
        for row in rows {
            // Some exporters put the endings only on the first staff.
            // Require identical repeat boundaries, counts and measure positions.
            if row.iter().any(|(_, bar)| bar.ending().is_some()) {
                continue;
            }
            let mut donors = marked.iter().copied().filter(|other| {
                other.len() == row.len()
                    && row.iter().zip(*other).all(|((at, a), (bt, b))| {
                        at == bt
                            && a.number() == b.number()
                            && self.repeat_starts.get(&key(a)) == self.repeat_starts.get(&key(b))
                            && self.open_repeat_barlines.contains(&key(a))
                                == self.open_repeat_barlines.contains(&key(b))
                            && a.right_barline().and_then(|bar| bar.repeat_direction())
                                == b.right_barline().and_then(|bar| bar.repeat_direction())
                    })
            });
            if let Some(source) = donors.next()
                && donors.all(|other| {
                    other
                        .iter()
                        .zip(source)
                        .all(|((_, a), (_, b))| a.ending() == b.ending())
                })
            {
                for ((_, bar), (_, peer)) in row.iter().zip(source) {
                    if let Some(start) = self.alternative_starts.get(&key(peer)).cloned() {
                        self.alternative_starts.insert(key(bar), start);
                    }
                    if let Some(&last) = self.alternative_ends.get(&key(peer)) {
                        self.alternative_ends.insert(key(bar), last);
                    }
                }
            }
        }
    }
}
