//! Associate grace notes with an attack in the same measure and voice.
use super::*;

pub(super) enum Role {
    Anchor,
    After { last: bool, beamed: bool },
    BeforeBeam(Beam),
}

pub(super) fn roles(stream: &Stream) -> HashMap<usize, Role> {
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
                    roles.insert(
                        previous,
                        Role::After {
                            last: false,
                            beamed: false,
                        },
                    );
                }
                roles.insert(
                    key,
                    Role::After {
                        last: true,
                        beamed: false,
                    },
                );
            } else {
                anchor = None;
            }
        } else {
            anchor = Some(key);
            last = None;
        }
    }
    mark_beams(stream, &mut roles);
    roles
}

// Only a complete primary beam binds grace notes. Leave unmatched marks
// isolated so a bracket cannot extend into the main note or another voice.
fn mark_beams(stream: &Stream, roles: &mut HashMap<usize, Role>) {
    let mut run = Vec::new();
    let mut onset = None;
    for event in stream.events() {
        let element = event.element();
        let key = element as *const StreamElement as usize;
        let primary = beams::beams(element)
            .and_then(|b| b.beams().first())
            .copied();
        let Some(beam) = primary.filter(|_| element.duration().is_some_and(Duration::is_grace))
        else {
            run.clear();
            continue;
        };
        let after = matches!(roles.get(&key), Some(Role::After { .. }));
        let group = (event.offset(), after);
        match beam {
            Beam::Start => {
                run.clear();
                onset = Some(group);
            }
            Beam::Continue | Beam::Stop if !run.is_empty() && onset == Some(group) => {}
            _ => {
                run.clear();
                continue;
            }
        }
        run.push((key, beam));
        if beam == Beam::Stop {
            for (id, position) in run.drain(..) {
                if let Some(Role::After { beamed, .. }) = roles.get_mut(&id) {
                    *beamed = true;
                } else {
                    roles.insert(id, Role::BeforeBeam(position));
                }
            }
        }
    }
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
            Some(Role::BeforeBeam(beam)) => self.append_before_grace(element, Some(*beam)),
            Some(Role::After { last, beamed }) => {
                self.append_grace(element, *beamed)?;
                if *last {
                    let close = self.embedded("} ");
                    self.append_to_context(close)?;
                }
                Ok(())
            }
            None => self.append_element(element),
        }
    }

    pub(super) fn append_before_grace(
        &mut self,
        element: &StreamElement,
        beam: Option<Beam>,
    ) -> Result<()> {
        if matches!(beam, None | Some(Beam::Start)) {
            let slash = element
                .duration()
                .and_then(Duration::grace)
                .is_some_and(|g| g.slash());
            let open = self.embedded(if slash {
                "\\acciaccatura { "
            } else {
                "\\grace { "
            });
            self.append_to_context(open)?;
        }
        self.append_grace(element, beam.is_some())?;
        if matches!(beam, None | Some(Beam::Stop)) {
            let close = self.embedded("} ");
            self.append_to_context(close)?;
        }
        Ok(())
    }

    fn append_grace(&mut self, element: &StreamElement, beamed: bool) -> Result<()> {
        let (kind, dots) = element
            .duration()
            .and_then(Duration::type_and_dots)
            .unwrap_or((crate::duration::DurationType::Eighth, 0));
        let duration = Duration::from_type_with_dots(kind, dots);
        let mut written = element.clone();
        match &mut written {
            StreamElement::Note(note) => {
                note.set_duration(duration);
                if !beamed {
                    note.set_beams(Beams::default());
                }
            }
            StreamElement::Chord(chord) => {
                chord.set_duration(duration);
                if !beamed {
                    chord.set_beams(Beams::default());
                }
            }
            StreamElement::Unpitched(note) => {
                note.written_mut().set_duration(duration);
                if !beamed {
                    note.written_mut().set_beams(Beams::default());
                }
            }
            StreamElement::PercussionChord(chord) => {
                chord.written_mut().set_duration(duration);
                if !beamed {
                    chord.written_mut().set_beams(Beams::default());
                }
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
