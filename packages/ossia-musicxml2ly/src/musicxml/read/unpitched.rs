//! Instrument references are local to a MusicXML part. Keep the original
//! instrument on each stroke even if LilyPond must use a conventional staff.
use crate::{instrument::Instrument, xml::Xml};
use ossia_types::DrumSound;
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
struct Assignment<'x> {
    definition: Option<&'x Xml>,
    midi: Option<&'x Xml>,
    ambiguous: bool,
}

pub(super) struct Sound {
    pub instrument: Arc<Instrument>,
    pub drum: Option<DrumSound>,
}

pub(super) struct Instruments<'x> {
    sounds: HashMap<&'x str, Option<Sound>>,
    pub drum_staff: bool,
}

impl<'x> Instruments<'x> {
    pub fn read(part: &Xml, definition: &'x Xml, multi_staff: bool) -> Self {
        let mut assignments = HashMap::<_, Assignment>::new();
        for node in &definition.children {
            if !matches!(node.tag.as_str(), "score-instrument" | "midi-instrument") {
                continue;
            }
            let id = node.get("id").unwrap_or("");
            let assignment = assignments.entry(id).or_default();
            let previous = if node.tag == "score-instrument" {
                assignment.definition.replace(node)
            } else {
                assignment.midi.replace(node)
            };
            assignment.ambiguous |= id.is_empty() || previous.is_some();
        }
        let sounds = assignments
            .into_iter()
            .map(|(id, a)| (id, (!a.ambiguous).then(|| a.sound())))
            .collect();
        let mut instruments = Self {
            sounds,
            drum_staff: false,
        };
        // A single unresolved member must not switch a whole mixed part
        // into drum mode, where ordinary pitches lose their positions.
        let mut found = false;
        if !multi_staff && !instruments.sounds.is_empty() {
            for measure in part.find_all("measure") {
                if measure
                    .find_all("attributes")
                    .flat_map(|a| a.find_all("staff-details"))
                    .filter_map(|d| d.find("staff-lines"))
                    .any(|n| n.stripped() != "5")
                {
                    return instruments;
                }
                for note in measure.find_all("note") {
                    if note.find("pitch").is_some() {
                        return instruments;
                    }
                    if note.find("unpitched").is_some() {
                        if instruments.resolve(note).and_then(|s| s.drum).is_none() {
                            return instruments;
                        }
                        found = true;
                    }
                }
            }
        }
        instruments.drum_staff = found;
        instruments
    }

    pub fn resolve(&self, note: &Xml) -> Option<&Sound> {
        let mut refs = note.find_all("instrument");
        match (refs.next(), refs.next()) {
            (Some(reference), None) => self.sounds.get(reference.get("id")?)?.as_ref(),
            (None, None) if self.sounds.len() == 1 => self.sounds.values().next()?.as_ref(),
            _ => None,
        }
    }
}

impl Assignment<'_> {
    // Both fields are one-based in MusicXML. A repeated or invalid
    // assignment is unusable, even if one value would be a known sound.
    fn midi_value(&self, tag: &str, max: u8) -> Option<u8> {
        let mut values = self.midi?.find_all(tag);
        let n = values.next()?.stripped().parse::<u8>().ok()?;
        (values.next().is_none() && (1..=max).contains(&n)).then(|| n - 1)
    }

    fn sound(&self) -> Sound {
        let name = self
            .definition
            .and_then(|i| i.find("instrument-name"))
            .map(Xml::stripped);
        let sound = self
            .definition
            .and_then(|i| i.find("instrument-sound"))
            .map(Xml::stripped);
        let channel = self.midi_value("midi-channel", 16);
        let key = self.midi_value("midi-unpitched", 128);
        let mut instrument = Instrument::default();
        instrument.set_name(name.map(str::to_owned));
        instrument.set_sound(sound.map(str::to_owned));
        instrument.set_percussion_pitch(key);
        instrument.set_midi_channel(channel);

        let named = name.and_then(DrumSound::from_name).or_else(|| {
            let id = sound?;
            let value = id
                .strip_prefix("drum.")
                .or_else(|| id.strip_prefix("cymbal."))?;
            DrumSound::from_name(&value.replace('.', ""))
        });
        // Do not reinterpret an unsupported explicit key by instrument name.
        let drum = if self.midi.is_some_and(|i| i.find("midi-channel").is_some())
            && channel != Some(ossia_types::GM_PERCUSSION_CHANNEL)
        {
            None
        } else if self
            .midi
            .is_some_and(|i| i.find("midi-unpitched").is_some())
        {
            key.and_then(|k| {
                named
                    .filter(|d| d.midi() == k)
                    .or_else(|| DrumSound::from_midi(k))
            })
        } else {
            named
        };
        Sound {
            instrument: Arc::new(instrument),
            drum,
        }
    }
}
