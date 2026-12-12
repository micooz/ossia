//! Resolve octave lines after reading all voices of a measure. A backup can
//! put the target note before its direction in document order.
use super::*;
use std::collections::btree_map::Entry;

pub(super) struct Mark<'x> {
    pub staff: i32,
    pub voice: &'x str,
    pub offset: FloatType,
    pub element: &'x Xml,
}

pub(super) struct OpenLine<'x> {
    measure: &'x Xml,
    offset: FloatType,
    span: Building,
}

impl Mark<'_> {
    fn shift(&self, side: Placement) -> Option<OctaveShift> {
        let size = self.element.get("size").unwrap_or("8").parse().ok()?;
        OctaveShift::from_size(size, side)
    }

    fn anchor(&self, measure: &MeasureIr, at: FloatType, release: bool) -> Option<usize> {
        let voices = measure
            .voices
            .iter()
            .filter(|voice| self.voice.is_empty() || voice.id == self.voice)
            .flat_map(|voice| &voice.items);
        measure
            .items
            .iter()
            .chain(voices)
            .filter(|item| item.staff == self.staff && item.is_note_or_rest() && !item.is_grace())
            .find(|item| {
                let time = if release {
                    item.offset + item.element.quarter_length()
                } else {
                    item.offset
                };
                (time - at).abs() < 1e-9
            })?
            .uid
    }
}

impl<'x> MeasureParser<'_, '_, 'x> {
    pub(super) fn resolve_octave_marks(&mut self) {
        // Like musicxml2ly, use the note cursor. Exporters can offset the
        // ends horizontally even past the adjacent note (e.g. 33d).
        self.octave_marks
            .sort_by(|a, b| a.offset.total_cmp(&b.offset));
        for mark in std::mem::take(&mut self.octave_marks) {
            if let Err(message) = self.apply_octave_mark(mark) {
                self.loss("octave-shift", message);
            }
        }
    }

    fn apply_octave_mark(&mut self, mark: Mark<'x>) -> std::result::Result<(), &'static str> {
        let id = mark.element.get("number").unwrap_or("1");
        // LilyPond has one ottava setting per staff, shared by voices.
        let entry = self.part.octave_lines.entry(mark.staff);
        match mark.element.get("type") {
            Some(direction @ ("up" | "down")) => {
                let Entry::Vacant(entry) = entry else {
                    return Err("overlapping octave line on the same staff omitted");
                };
                // MusicXML describes the direction the written notes move.
                let side = if direction == "down" {
                    Placement::Above
                } else {
                    Placement::Below
                };
                let shift = mark.shift(side).ok_or("unsupported octave line size")?;
                let first = mark
                    .anchor(&self.measure, mark.offset, false)
                    .ok_or("octave line has no starting note or rest")?;
                let mut span = Building::new(SpannerKind::Ottava, Some(id));
                span.shift = Some(shift);
                span.placement = Some(side);
                span.add(first);
                entry.insert(OpenLine {
                    measure: self.element,
                    offset: mark.offset,
                    span,
                });
            }
            Some(kind @ ("continue" | "stop")) => {
                let Entry::Occupied(entry) = entry else {
                    return Err("octave line has no start on this staff");
                };
                let span = &entry.get().span;
                if span.id_local.as_deref() != Some(id) {
                    return Err("octave line number does not match the start");
                }
                if mark.element.get("size").is_some()
                    && span.placement.and_then(|side| mark.shift(side)) != span.shift
                {
                    entry.remove();
                    return Err("octave line size does not match the start");
                }
                if kind == "continue" {
                    return Ok(());
                }
                let mut line = entry.remove();
                let last = self
                    .octave_stop(&mark, &line)
                    .ok_or("octave line has no ending note or rest")?;
                line.span.add(last);
                line.span.complete = true;
                self.part.importer.state.spanners.push(line.span);
            }
            _ => return Err("unknown octave line type"),
        }
        Ok(())
    }

    fn octave_stop(&self, mark: &Mark<'_>, line: &OpenLine<'_>) -> Option<usize> {
        // Finale writes the stop before the last note. At a barline
        // there is no such attack, so use the previous release.
        if self.part.importer.finale
            && let Some(uid) = mark.anchor(&self.measure, mark.offset, false)
        {
            return Some(uid);
        }
        if std::ptr::eq(line.measure, self.element) && line.offset == mark.offset {
            return None;
        }
        if mark.offset == 0.0 {
            let previous = self.part.measures.last()?;
            mark.anchor(previous, previous.highest_time(), true)
        } else {
            mark.anchor(&self.measure, mark.offset, true)
        }
    }
}

impl PartParser<'_, '_> {
    pub(super) fn report_open_octave_lines(&mut self) {
        for line in self.octave_lines.values() {
            self.importer.unclosed_line(
                &self.id,
                line.measure,
                "octave-shift",
                "unclosed octave line omitted",
            );
        }
    }
}
