use crate::events::Event;
use crate::notes::{Note, Voice};
use crate::{invalid_events, Result};

struct OpenSlur<'a> {
    phrasing: bool,
    id: String,
    number: u8,
    event: &'a Event,
}

pub(super) struct Slurs<'a, 'b> {
    open: Vec<OpenSlur<'a>>,
    recover: bool,
    omitted: Vec<(&'a Event, &'static str)>,
    source: &'b str,
}

impl<'a, 'b> Slurs<'a, 'b> {
    pub(super) fn new(source: &'b str, recover: bool) -> Self {
        Self {
            open: Vec::new(),
            source,
            recover,
            omitted: Vec::new(),
        }
    }

    pub(super) fn finish(
        mut self,
        voice: &mut Voice,
        warnings: &mut crate::Warnings<'_>,
    ) -> Result<()> {
        for start in std::mem::take(&mut self.open) {
            self.omit(start.event, "an unclosed slur")?;
            let event = start.event;
            let anchor = if event.grace == 0 {
                voice.notes.get_mut(&event.time)
            } else {
                voice
                    .graces
                    .get_mut(&event.time)
                    .and_then(|group| group.iter_mut().find(|(offset, _)| *offset == event.grace))
                    .map(|(_, note)| note)
            }
            .ok_or_else(invalid_events)?;
            anchor
                .slurs
                .retain(|&(number, kind, _)| number != start.number || kind != "start");
        }
        for (event, reason) in self.omitted {
            warnings.report(
                event,
                ossia_types::MusicXmlWarningKind::Slur,
                &format!("Omitted {reason}"),
            );
        }
        Ok(())
    }

    pub(super) fn omit(&mut self, event: &'a Event, reason: &'static str) -> Result<()> {
        if !self.recover {
            return Err(event.fail(self.source, reason));
        }
        self.omitted.push((event, reason));
        Ok(())
    }

    pub(super) fn apply(
        &mut self,
        note: &mut Note,
        event: &'a Event,
        kind: &str,
        direction: i8,
        id: String,
        placement: i8,
    ) -> Result<()> {
        let phrasing = kind == "phrasing-slur-event";
        let open = self
            .open
            .iter()
            .position(|s| s.phrasing == phrasing && s.id == id);
        match (direction, open) {
            (-1, None) => {
                let number = (1..=16)
                    .find(|number| !self.open.iter().any(|s| s.number == *number))
                    .ok_or_else(|| event.fail(self.source, "more than sixteen concurrent slurs"))?;
                self.open.push(OpenSlur {
                    phrasing,
                    id,
                    number,
                    event,
                });
                note.slurs.push((number, "start", placement));
            }
            (1, Some(index)) => {
                let start = self.open.swap_remove(index);
                note.slurs.push((start.number, "stop", 0));
            }
            (-1, Some(_)) => self.omit(event, "a duplicate slur start")?,
            (1, None) => self.omit(event, "an unmatched slur stop")?,
            _ => return Err(invalid_events()),
        }
        Ok(())
    }
}
