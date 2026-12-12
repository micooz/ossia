//! Pair hairpins in musical order after all voices of a measure are known.
use super::*;

pub(super) struct Mark<'x> {
    pub staff: i32,
    pub voice: &'x str,
    pub offset: FloatType,
    pub seq: usize,
    pub placement: Option<Placement>,
    pub element: &'x Xml,
}

pub(super) struct Open<'x> {
    measure: &'x Xml,
    bar: usize,
    start: Mark<'x>,
    voice: String,
    first: Anchor,
}

struct Anchor {
    uid: usize,
    seq: usize,
    delay: Option<FloatType>,
    grace: bool,
}

impl Mark<'_> {
    fn number(&self) -> &str {
        self.element.get("number").unwrap_or("1")
    }

    fn anchor(&self, measure: &MeasureIr, voice: &str, stop: bool) -> Option<(String, Anchor)> {
        let voices = measure
            .voices
            .iter()
            .filter(|v| voice.is_empty() || v.id == voice)
            .flat_map(|v| v.items.iter().map(move |item| (v.id.as_str(), item)));
        let items = measure
            .items
            .iter()
            .filter(|_| voice.is_empty() || voice == "1")
            .map(|item| ("1", item))
            .chain(voices)
            .filter(|(_, item)| item.staff == self.staff && item.is_note_or_rest());
        // Grace attacks share the principal note's offset. Source order
        // distinguishes starting on a grace from starting on the beat.
        // Some writers put a start at the very end of the preceding
        // measure. Anchor it to that release, without crossing a silent gap.
        let at_barline = !stop && (self.offset - measure.highest_time()).abs() < 1e-9;
        let mut best = None;
        for (id, item) in items {
            let delta = self.offset - item.offset;
            let length = item.element.quarter_length();
            let grace = item.is_grace();
            let delay = if grace && delta.abs() < 1e-9 && (item.seq < self.seq) == stop {
                if stop { None } else { Some(0.0) }
            } else if grace {
                continue;
            } else if !stop && delta.abs() < 1e-9 {
                Some(0.0)
            } else if stop && (delta - length).abs() < 1e-9 {
                None
            } else if at_barline && (delta - length).abs() < 1e-9 {
                Some(length)
            } else if delta > 0.0 && delta < length {
                // A direction between attacks is timed inside the held note.
                Some(delta)
            } else {
                continue;
            };
            // After a backup, prefer the following attack over a note
            // already sounding in another voice on the same staff.
            let priority = (
                delay.is_none_or(|value| value == 0.0),
                (item.seq < self.seq) == stop,
                grace,
                if stop {
                    item.seq
                } else {
                    usize::MAX - item.seq
                },
            );
            if best.as_ref().is_none_or(|(old, _, _)| priority > *old) {
                best = Some((
                    priority,
                    id,
                    Anchor {
                        uid: item.uid?,
                        seq: item.seq,
                        delay,
                        grace,
                    },
                ));
            }
        }
        best.map(|(_, id, anchor)| (id.to_owned(), anchor))
    }
}

impl<'x> MeasureParser<'_, '_, 'x> {
    pub(super) fn resolve_wedges(&mut self) {
        self.wedge_marks
            .sort_by(|a, b| a.offset.total_cmp(&b.offset));
        for mark in std::mem::take(&mut self.wedge_marks) {
            if let Err(message) = self.apply_wedge(mark) {
                self.loss("wedge", message);
            }
        }
    }

    fn apply_wedge(&mut self, mut mark: Mark<'x>) -> std::result::Result<(), &'static str> {
        let open = &mut self.part.wedges;
        match mark.element.get("type") {
            Some("crescendo" | "diminuendo") => {
                let (voice, first) = mark
                    .anchor(&self.measure, mark.voice, false)
                    .ok_or("hairpin has no starting note or rest")?;
                // Each LilyPond voice can have one running hairpin.
                if open
                    .iter()
                    .any(|w| w.start.staff == mark.staff && w.voice == voice)
                {
                    return Err("overlapping hairpin in the same voice omitted");
                }
                open.push(Open {
                    measure: self.element,
                    bar: self.part.measures.len(),
                    start: mark,
                    voice,
                    first,
                });
            }
            Some(kind @ ("continue" | "stop")) => {
                let mut matches = open.iter().enumerate().filter(|(_, w)| {
                    w.start.staff == mark.staff
                        && w.start.number() == mark.number()
                        && (mark.voice.is_empty() || mark.voice == w.voice)
                });
                let (index, _) = matches.next().ok_or("hairpin has no matching start")?;
                if matches.next().is_some() {
                    return Err("ambiguous hairpin voice");
                }
                if kind == "continue" {
                    return Ok(());
                }
                let line = open.remove(index);
                let mut bar = self.part.measures.len();
                let end = mark.anchor(&self.measure, &line.voice, true).or_else(|| {
                    if line.bar == bar || mark.offset != 0.0 {
                        return None;
                    }
                    let previous = self.part.measures.last()?;
                    bar -= 1;
                    mark.offset = previous.highest_time();
                    mark.seq = usize::MAX;
                    mark.anchor(previous, &line.voice, true)
                });
                let (_, last) = end.ok_or("hairpin has no ending note or rest")?;
                if line.bar == bar
                    && line.start.offset == mark.offset
                    && !(line.first.grace && last.grace && line.first.seq <= last.seq)
                {
                    return Err("empty hairpin omitted");
                }
                let span = line.finish(&mark, last)?;
                if line.bar < bar && line.voice == "1" {
                    self.part.continuous_voice_bars.push(line.bar..=bar);
                }
                self.part.importer.state.spanners.push(span);
                if !matches!(line.start.element.get("line-type"), None | Some("solid")) {
                    return Err("hairpin line style omitted");
                }
            }
            _ => return Err("unknown hairpin type"),
        }
        Ok(())
    }
}

impl Open<'_> {
    fn finish(&self, stop: &Mark<'_>, last: Anchor) -> std::result::Result<Building, &'static str> {
        let start = self.start.element;
        let crescendo = start.get("type") == Some("crescendo");
        let kind = if crescendo {
            SpannerKind::Crescendo
        } else {
            SpannerKind::Diminuendo
        };
        let mut span = Building::new(kind, Some(self.start.number()));
        span.placement = self.start.placement.or(stop.placement).or(span.placement);
        let (tip, wide) = if crescendo {
            (start, stop.element)
        } else {
            (stop.element, start)
        };
        let spread = wide
            .get("spread")
            .map(parse_float)
            .unwrap_or(Some(15.0))
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or("invalid hairpin spread")?;
        let color = match start.get("color") {
            Some(color) => Some(rgb(color).ok_or("unsupported hairpin color")?),
            None => None,
        };
        span.hairpin = Some(Hairpin {
            start_delay: self.first.delay.unwrap_or_default(),
            stop_delay: last.delay,
            spread,
            color,
            circled_tip: yes(tip.get("niente")),
        });
        span.add(self.first.uid);
        span.add(last.uid);
        span.complete = true;
        Ok(span)
    }
}

impl PartParser<'_, '_> {
    pub(super) fn report_open_wedges(&mut self) {
        for line in &self.wedges {
            self.importer.unclosed_line(
                &self.id,
                line.measure,
                "wedge",
                "unclosed hairpin omitted",
            );
        }
    }
}
