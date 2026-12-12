//! Associate grace notes with an attack in the same measure and voice.
use super::*;

pub(super) enum Role {
    Anchor,
    After { last: bool },
}

pub(super) fn after_graces(stream: &Stream) -> HashMap<usize, Role> {
    let mut roles = HashMap::new();
    let end = stream.end_offset();
    let mut anchor = None;
    let mut last = None;
    for event in stream.events() {
        let element = event.element();
        if !matches!(
            element,
            StreamElement::Note(_)
                | StreamElement::Chord(_)
                | StreamElement::Unpitched(_)
                | StreamElement::PercussionChord(_)
                | StreamElement::Rest(_)
        ) {
            continue;
        }
        let key = element as *const StreamElement as usize;
        if let Some(grace) = element.duration().and_then(Duration::grace) {
            if let Some(main) = anchor
                && grace
                    .after_previous()
                    .unwrap_or(last.is_some() || event.offset() >= end - 1e-9)
            {
                roles.insert(main, Role::Anchor);
                if let Some(previous) = last.replace(key) {
                    roles.insert(previous, Role::After { last: false });
                }
                roles.insert(key, Role::After { last: true });
            } else {
                anchor = None;
            }
        } else {
            anchor = Some(key);
            last = None;
        }
    }
    roles
}

impl<'a> Converter<'a> {
    pub(super) fn append_with_graces(
        &mut self,
        element: &'a StreamElement,
        roles: &HashMap<usize, Role>,
    ) -> Result<()> {
        match roles.get(&(element as *const StreamElement as usize)) {
            Some(Role::Anchor) => {
                let open = self.embedded("\\afterGrace { ");
                self.append_to_context(open)?;
                self.append_element(element)?;
                let next = self.embedded("} { ");
                self.append_to_context(next)
            }
            Some(Role::After { last }) => {
                self.append_grace(element)?;
                if *last {
                    let close = self.embedded("} ");
                    self.append_to_context(close)?;
                }
                Ok(())
            }
            None => self.append_element(element),
        }
    }

    pub(super) fn append_grace(&mut self, element: &StreamElement) -> Result<()> {
        let (kind, dots) = element
            .duration()
            .and_then(Duration::type_and_dots)
            .unwrap_or((crate::duration::DurationType::Eighth, 0));
        let duration = Duration::from_type_with_dots(kind, dots);
        let mut written = element.clone();
        match &mut written {
            StreamElement::Note(note) => {
                note.set_duration(duration);
                note.set_beams(Beams::default());
            }
            StreamElement::Chord(chord) => {
                chord.set_duration(duration);
                chord.set_beams(Beams::default());
            }
            StreamElement::Unpitched(note) => {
                note.written_mut().set_duration(duration);
                note.written_mut().set_beams(Beams::default());
            }
            StreamElement::PercussionChord(chord) => {
                chord.written_mut().set_duration(duration);
                chord.written_mut().set_beams(Beams::default());
            }
            StreamElement::Rest(rest) => rest.set_duration(duration),
            _ => return Ok(()),
        }
        let marks = self
            .marks
            .get(&(element as *const StreamElement as usize))
            .cloned()
            .unwrap_or_default();
        marks.hairpin.open(self, None)?;
        self.append_owned(written, &marks.lines)?;
        for id in &marks.slur_stops {
            let mark = self.embedded(format!("\\={id}) "));
            self.append_to_context(mark)?;
        }
        for id in &marks.slur_starts {
            let mark = self.embedded(format!("\\={id}( "));
            self.append_to_context(mark)?;
        }
        marks.hairpin.close(self)
    }
}
