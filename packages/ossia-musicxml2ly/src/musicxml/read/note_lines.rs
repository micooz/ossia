//! Lines whose endpoints are attached to MusicXML notes, including graces.
use super::*;

pub(super) struct Open<'x> {
    feature: &'static str,
    measure: &'x Xml,
    bar: usize,
    staff: i32,
    voice: String,
    index: usize,
    hidden: bool,
}

impl<'x> MeasureParser<'_, '_, 'x> {
    pub(super) fn note_line(
        &mut self,
        mark: &'x Xml,
        note: &'x Xml,
        uid: usize,
        trill: Option<&Xml>,
    ) -> Result<()> {
        let (feature, kind) = match mark.tag.as_str() {
            "wavy-line" => ("wavy-line", SpannerKind::TrillExtension),
            "glissando" => ("glissando", SpannerKind::Glissando),
            "slide" => ("slide", SpannerKind::Glissando),
            _ => unreachable!(),
        };
        let number = mark.get("number").unwrap_or("1");
        let staff = staff_number(note).max(1);
        let voice = match note.child_text("voice") {
            "" => self.last_voice.as_deref().unwrap_or("1"),
            id => id,
        };
        let bar = self.part.measures.len();
        let lines = &mut self.part.note_lines;
        let spans = &mut self.part.importer.state.spanners;
        let active = lines.iter().position(|line| {
            line.staff == staff && line.voice == voice && spans[line.index].kind == kind
        });
        let hidden = note.get("print-object") == Some("no");
        match mark.get("type") {
            Some("start") => {
                if active.is_some() {
                    self.loss(feature, "overlapping lines in one voice");
                    return Ok(());
                }
                let mut span = Building::new(kind, Some(number));
                span.placement = placement_of(mark).or_else(|| trill.and_then(placement_of));
                if kind == SpannerKind::Glissando {
                    let default = if feature == "slide" {
                        span.slide = SlideType::Continuous;
                        "solid"
                    } else {
                        "wavy"
                    };
                    let style = mark
                        .get("line-type")
                        .unwrap_or(default)
                        .to_ascii_lowercase();
                    if !matches!(style.as_str(), "solid" | "dashed" | "dotted" | "wavy") {
                        return Err(import_error(format!("not a valid value: {style}")));
                    }
                    span.line_type = Some(style);
                    if !mark.stripped().is_empty() {
                        span.label = Some(mark.stripped().to_owned());
                    }
                }
                span.note_line = Some(NoteLine {
                    color: mark.get("color").and_then(rgb),
                    trill_mark: trill.is_some(),
                    trill_color: trill.and_then(|t| t.get("color")).and_then(rgb),
                });
                span.add(uid);
                lines.push(Open {
                    feature,
                    measure: self.element,
                    bar,
                    staff,
                    voice: voice.to_owned(),
                    index: spans.len(),
                    hidden,
                });
                spans.push(span);
                if [Some(mark), trill]
                    .into_iter()
                    .flatten()
                    .any(|m| m.get("color").is_some_and(|c| rgb(c).is_none()))
                {
                    self.loss(feature, "unsupported line color omitted");
                }
            }
            Some(action @ ("stop" | "continue")) => {
                let Some(index) = active.filter(|&i| {
                    lines[i].feature == feature
                        && spans[lines[i].index].id_local.as_deref() == Some(number)
                }) else {
                    self.loss(feature, "line has no matching start in this voice");
                    return Ok(());
                };
                if action == "continue" {
                    return Ok(());
                }
                let line = lines.remove(index);
                let span = &mut spans[line.index];
                if line.hidden || hidden {
                    self.loss(feature, "line with a hidden endpoint omitted");
                    return Ok(());
                }
                // LilyPond connects a glissando to the next attack. Do not
                // draw a shorter, misleading line over an intervening note.
                if kind == SpannerKind::Glissando {
                    let last_attack = |m: &MeasureIr| {
                        m.voices
                            .iter()
                            .find(|v| v.id == voice)
                            .map_or(&m.items, |v| &v.items)
                            .iter()
                            .rev()
                            .find(|i| i.staff == staff && i.is_note_or_rest())
                            .and_then(|i| i.uid)
                    };
                    let previous = if line.bar == bar {
                        last_attack(&self.measure)
                    } else if line.bar + 1 == bar && self.offset == 0.0 {
                        last_attack(&self.part.measures[line.bar])
                    } else {
                        None
                    };
                    if previous != span.uids.first().copied() {
                        self.loss(feature, "non-adjacent slide endpoints omitted");
                        return Ok(());
                    }
                }
                span.add(uid);
                span.complete = true;
                if line.bar < bar && voice == "1" {
                    self.part.continuous_voice_bars.push(line.bar..=bar);
                }
            }
            _ => self.loss(feature, "unknown note line type"),
        }
        Ok(())
    }
}

impl PartParser<'_, '_> {
    pub(super) fn report_open_note_lines(&mut self) {
        for line in &self.note_lines {
            self.importer.unclosed_line(
                &self.id,
                line.measure,
                line.feature,
                "unclosed note line omitted",
            );
        }
    }
}
