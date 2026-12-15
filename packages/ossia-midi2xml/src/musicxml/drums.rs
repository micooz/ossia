//! One unpitched staff, with a distinct MusicXML instrument per GM key.
use super::{triplets, Chord, QuantizedNote};
use ossia_types::{AppError, DrumSound, UnpitchedSound, GM_PERCUSSION_CHANNEL};
use std::{collections::BTreeMap, fmt::Write};

pub(super) struct Kit {
    part_number: usize,
    sounds: BTreeMap<u8, DrumSound>,
    attacks: BTreeMap<(u64, u8), QuantizedNote>,
    velocity_range: BTreeMap<u8, (u8, u8)>,
}

impl Kit {
    pub(super) fn new(part_number: usize, notes: &[QuantizedNote]) -> Result<Self, AppError> {
        let mut sounds = BTreeMap::new();
        let mut attacks = BTreeMap::new();
        let mut velocity_range = BTreeMap::new();
        for &note in notes {
            let key = note.pitch;
            let sound = DrumSound::from_midi(key)
                .ok_or_else(|| AppError::unsupported(format!("unmapped drum key {key}")))?;
            sounds.insert(key, sound);
            if attacks.insert((note.start_tick, key), note).is_some() {
                return Err(AppError::invalid("duplicate drum attack"));
            }
            let (low, high) = velocity_range
                .entry(key)
                .or_insert((note.velocity, note.velocity));
            *low = (*low).min(note.velocity);
            *high = (*high).max(note.velocity);
        }
        Ok(Self {
            part_number,
            sounds,
            attacks,
            velocity_range,
        })
    }

    pub(super) fn write_instruments(&self, xml: &mut String) -> Result<(), AppError> {
        let part = self.part_number;
        for (pitch, sound) in &self.sounds {
            write!(xml, r#"<score-instrument id="P{part}-D{pitch}"><instrument-name>{}</instrument-name></score-instrument>"#, sound.name()).unwrap();
        }
        for &pitch in self.sounds.keys() {
            let (channel, unpitched) = UnpitchedSound::musicxml_midi(GM_PERCUSSION_CHANNEL, pitch)
                .ok_or_else(|| AppError::invalid("invalid drum MIDI mapping"))?;
            write!(xml, r#"<midi-instrument id="P{part}-D{pitch}"><midi-channel>{channel}</midi-channel><midi-unpitched>{unpitched}</midi-unpitched></midi-instrument>"#).unwrap();
        }
        Ok(())
    }

    pub(super) fn voices(&self) -> Result<[Vec<Vec<Chord>>; 2], AppError> {
        let mut voices: [Vec<Chord>; 2] = [Vec::new(), Vec::new()];
        for note in self.attacks.values() {
            let voice = &mut voices[usize::from(self.sounds[&note.pitch].foot())];
            if let Some(prev) = voice.last_mut() {
                if prev.start_tick == note.start_tick && prev.end_tick == note.end_tick {
                    prev.pitches.push((note.pitch, note.end_tick));
                    continue;
                }
                if prev.end_tick > note.start_tick {
                    return Err(AppError::invalid("overlapping drum attacks in one voice"));
                }
                // Complete the middle rest of a long-short shuffle so that
                // the tuplet spans exactly one beat.
                if prev.end_tick - prev.start_tick == 160
                    && note.start_tick - prev.end_tick == 160
                    && note.end_tick - note.start_tick == 160
                {
                    let start_tick = prev.end_tick;
                    voice.push(Chord {
                        start_tick,
                        end_tick: note.start_tick,
                        pitches: Vec::new(),
                        staccato: false,
                        triplet: None,
                    });
                }
            }
            voice.push(Chord {
                start_tick: note.start_tick,
                end_tick: note.end_tick,
                pitches: vec![(note.pitch, note.end_tick)],
                staccato: false,
                triplet: None,
            });
        }
        for voice in &mut voices {
            triplets::mark(voice)?;
        }
        Ok([
            voices.into_iter().filter(|v| !v.is_empty()).collect(),
            Vec::new(),
        ])
    }

    pub(super) fn voice_number(&self, index: usize) -> usize {
        // In a pedal-only part, both attacks and rests belong to voice 2.
        if self.sounds.values().all(|sound| sound.foot()) {
            2
        } else {
            index + 1
        }
    }

    pub(super) fn write_chord(
        &self,
        xml: &mut String,
        chord: &Chord,
        voice: usize,
        kind: &str,
        dots: u8,
        beam: Option<&str>,
    ) -> Result<(), AppError> {
        let part = self.part_number;
        let duration = chord.end_tick - chord.start_tick;
        let tuplet = "<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>";
        if chord.pitches.is_empty() {
            write!(xml,"<note><rest/><duration>{duration}</duration><voice>{voice}</voice><type>{kind}</type>{tuplet}<staff>1</staff></note>").unwrap();
            return Ok(());
        }
        for (index, &(pitch, _)) in chord.pitches.iter().enumerate() {
            let sound = self.sounds[&pitch];
            let stem = if sound.foot() { "down" } else { "up" };
            let (step, octave) = UnpitchedSound::musicxml_display(sound.position())
                .ok_or_else(|| AppError::invalid("invalid drum position"))?;
            let velocity = self.attacks[&(chord.start_tick, pitch)].velocity;
            let (low, high) = self.velocity_range[&pitch];
            // Uniform model velocities provide no articulation evidence.
            let accent = high - low >= 32 && velocity >= 110;
            let ghost = high - low >= 32
                && velocity <= 40
                && matches!(
                    sound,
                    DrumSound::Snare | DrumSound::AcousticSnare | DrumSound::ElectricSnare
                );
            let parentheses = if ghost { " parentheses=\"yes\"" } else { "" };
            xml.push_str("<note>");
            if index > 0 {
                xml.push_str("<chord/>");
            }
            write!(xml, "<unpitched><display-step>{step}</display-step><display-octave>{octave}</display-octave></unpitched><duration>{duration}</duration><instrument id=\"P{part}-D{pitch}\"/><voice>{voice}</voice><type>{kind}</type>").unwrap();
            for _ in 0..dots {
                xml.push_str("<dot/>");
            }
            if chord.triplet.is_some() {
                xml.push_str(tuplet);
            }
            write!(
                xml,
                "<stem>{stem}</stem><notehead{parentheses}>{}</notehead><staff>1</staff>",
                sound.notehead()
            )
            .unwrap();
            if let Some(beam) = beam.filter(|_| index == 0) {
                write!(xml, "<beam number=\"1\">{beam}</beam>").unwrap();
            }
            let edge = chord.triplet.filter(|_| index == 0).and_then(|t| t.edge);
            let technique = sound.musicxml_technique();
            if edge.is_some() || accent || technique.is_some() {
                xml.push_str("<notations>");
                if let Some(edge) = edge {
                    write!(xml, "<tuplet type=\"{edge}\"/>").unwrap();
                }
                if let Some((mark, placement)) = technique {
                    write!(
                        xml,
                        r#"<technical><{mark} placement="{placement}"/></technical>"#
                    )
                    .unwrap();
                }
                if accent {
                    xml.push_str("<articulations><accent/></articulations>");
                }
                xml.push_str("</notations>");
            }
            xml.push_str("</note>");
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/musicxml/drums.rs"]
mod tests;
