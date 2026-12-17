use super::events::Sound;
use super::score::Part;
use super::write::Xml;
use super::{invalid_events, Result};
use ossia_types::UnpitchedSound;
use std::collections::BTreeMap;

/// One written, unpitched sound. Neither its staff position nor its MIDI
/// assignment identifies the instrument.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Unpitched {
    pub instrument: UnpitchedSound,
    /// Zero-based MIDI channel and key, when the source provides a mapping.
    pub midi: Option<(u8, u8)>,
    pub position: i8,
    pub notehead: &'static str,
    pub technique: Option<(&'static str, &'static str)>,
}

impl Unpitched {
    pub fn instrument_id(&self, part: usize) -> String {
        format!("P{part}-I{}", self.instrument.id)
    }

    pub fn write_display(&self, xml: &mut Xml) -> Result<()> {
        let (step, octave) =
            UnpitchedSound::musicxml_display(self.position).ok_or_else(invalid_events)?;
        xml.start("unpitched", &[])?;
        xml.value("display-step", step)?;
        xml.value("display-octave", octave)?;
        xml.end("unpitched")
    }
}

pub(super) fn write_instruments(xml: &mut Xml, number: usize, part: &Part) -> Result<()> {
    let heads = part
        .staves
        .iter()
        .flat_map(|staff| &staff.voices)
        .flat_map(|voice| {
            voice
                .notes
                .values()
                .chain(voice.graces.values().flatten().map(|(_, note)| note))
                .chain(
                    voice
                        .after_graces
                        .values()
                        .flatten()
                        .map(|(_, _, note)| note),
                )
        })
        .flat_map(|note| &note.heads);
    let mut instruments = BTreeMap::new();
    for head in heads {
        if let Sound::Unpitched(sound) = &head.sound {
            // Technique and appearance can change between strokes of one instrument.
            if instruments
                .insert(sound.instrument.id.as_str(), sound)
                .is_some_and(|prior| {
                    prior.instrument.name != sound.instrument.name || prior.midi != sound.midi
                })
            {
                return Err(invalid_events());
            }
        }
    }
    // MusicXML requires all instrument declarations before the MIDI assignments.
    for sound in instruments.values() {
        xml.score_instrument(&sound.instrument_id(number), &sound.instrument.name)?;
    }
    for sound in instruments.values() {
        let Some((channel, key)) = sound.midi else {
            continue;
        };
        let (channel, unpitched) =
            UnpitchedSound::musicxml_midi(channel, key).ok_or_else(invalid_events)?;
        xml.start("midi-instrument", &[("id", &sound.instrument_id(number))])?;
        xml.value("midi-channel", channel)?;
        xml.value("midi-unpitched", unpitched)?;
        xml.end("midi-instrument")?;
    }
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct DrumStyle(String, i8, String, i8, i16);

impl DrumStyle {
    pub(super) fn resolve(
        self,
        name: String,
        event: &super::events::Event,
        source: &str,
    ) -> Result<Sound> {
        let Self(head, position, sign, direction, key) = self;
        let unsupported = || event.fail(source, format_args!("this drum style for {name}"));
        let notehead = match head.as_str() {
            "default" => "normal",
            "cross" => "x",
            "xcircle" => "circle-x",
            "diamond" => "diamond",
            "triangle" => "triangle",
            "mi" => "mi",
            _ => return Err(unsupported()),
        };
        let placement = if direction < 0 { "below" } else { "above" };
        let technique = match sign.as_str() {
            "" => None,
            "open" => Some(("open-string", placement)),
            "stopped" => Some(("stopped", placement)),
            _ => return Err(unsupported()),
        };
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || UnpitchedSound::musicxml_display(position).is_none()
        {
            return Err(unsupported());
        }
        let midi = match key {
            -1 => None,
            0..=127 => Some((ossia_types::GM_PERCUSSION_CHANNEL, key as u8)),
            _ => return Err(unsupported()),
        };
        let instrument = ossia_types::DrumSound::from_lily(&name)
            .map(UnpitchedSound::from)
            .unwrap_or_else(|| UnpitchedSound {
                id: format!("drum-{name}"),
                name,
                name_zh: None,
            });
        Ok(Sound::Unpitched(Box::new(Unpitched {
            instrument,
            midi,
            position,
            notehead,
            technique,
        })))
    }
}
