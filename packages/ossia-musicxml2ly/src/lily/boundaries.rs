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

impl Converter<'_> {
    pub(super) fn prepare_boundaries(&mut self, score: &Stream) -> Result<()> {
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
        for row in &rows {
            let mut previous = None;
            for &(offset, bar) in row {
                let length = bar
                    .leaves()
                    .iter()
                    .filter(|(at, _)| *at == 0.0)
                    .filter_map(|(_, note)| {
                        self.grace_padding
                            .get(&(*note as *const StreamElement as usize))
                    })
                    .map(|group| group.total)
                    .fold(0.0, FloatType::max);
                openings
                    .entry(offset.to_bits())
                    .or_insert_with(Vec::new)
                    .push((previous, bar, length));
                previous = Some(key(bar));
            }
        }
        for group in openings.values() {
            let longest = group
                .iter()
                .map(|(_, _, length)| *length)
                .fold(0.0, FloatType::max);
            let repeat = group.iter().any(|(_, bar, _)| {
                self.repeat_starts.contains_key(&key(bar))
                    || self.open_repeat_barlines.contains(&key(bar))
            });
            if longest == 0.0 && !repeat {
                continue;
            }
            for &(previous, bar, length) in group {
                if let Some(previous) = previous {
                    self.automatic_bars.insert(previous);
                }
                // A parallel skip aligns the repeat without delaying the notes.
                if longest == 0.0 {
                    continue;
                }
                let breaks = bar
                    .events()
                    .iter()
                    .filter(|event| !self.ignore_page_layout && event.offset() == 0.0)
                    .filter_map(|event| opening_break(event.element()))
                    .map(|command| format!("{command} "))
                    .collect::<String>();
                if !breaks.is_empty() || (repeat && length < longest) {
                    let skip = scaled_duration(longest)?;
                    self.opening_skips
                        .insert(key(bar), format!("\\grace {{ {breaks}s{skip} }} "));
                }
            }
        }
        Ok(())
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
