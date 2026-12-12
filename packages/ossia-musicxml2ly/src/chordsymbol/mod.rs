//! Chord symbols read from structured MusicXML harmony elements.

use crate::{
    display::Drawn,
    duration::{Duration, DurationType},
    error::{Error, Result},
    notation::Placement,
    pitch::Pitch,
};

mod realize;
mod tables;

pub(crate) use realize::{ChordStepModification, ChordStepModificationType};
pub(crate) use tables::resolve_kind_alias;

#[derive(Clone, Debug, PartialEq)]
pub struct ChordSymbol {
    figure: String,
    root: Pitch,
    bass: Option<Pitch>,
    kind: String,
    modifications: Vec<ChordStepModification>,
    duration: Duration,
    kind_text: Drawn<Option<String>>,
    placement: Drawn<Option<Placement>>,
    frame: Option<String>,
}

impl ChordSymbol {
    pub fn no_chord(text: Option<String>) -> Self {
        Self {
            figure: "N.C.".to_string(),
            root: Pitch::default(),
            bass: None,
            kind: "none".to_string(),
            modifications: Vec::new(),
            duration: Duration::from_type(DurationType::Zero),
            kind_text: Drawn(Some(text.unwrap_or_else(|| "N.C.".to_string()))),
            placement: Drawn(None),
            frame: None,
        }
    }

    /// Keep the written figure separate from the bass inferred from an inversion.
    pub fn from_harmony(root: Pitch, kind: &str, bass: Option<Pitch>, text: &str) -> Result<Self> {
        let mut figure = root.name();
        let mut kind_text = (!text.is_empty()).then(|| text.to_string());
        // A slash bass can be spelled in the default figure only with whole
        // semitone accidentals. Other spellings use the explicit kind label.
        let slash = bass.as_ref().filter(|p| p.name() != figure);
        if let Some(entry) = tables::chord_type_named(kind)
            && slash.is_none_or(Pitch::is_twelve_tone)
        {
            figure.push_str(entry.abbreviation);
            if let Some(pitch) = slash {
                figure.push('/');
                figure.push_str(&pitch.name());
            }
        } else {
            // The fallback figure accepts only sharps after the root letter.
            // Keep its diagnostic for a suffix it cannot interpret.
            let suffix = root.accidental().modifier().trim_start_matches('#');
            if !suffix.is_empty() {
                return Err(Error::Chord(format!(
                    "Invalid chord abbreviation '{suffix}'; see music21.harmony.CHORD_TYPES for valid abbreviations or specify all alterations."
                )));
            }
            kind_text.get_or_insert_with(|| format!("({kind})"));
        }
        Ok(Self {
            figure,
            root,
            bass,
            kind: kind.to_string(),
            kind_text: Drawn(kind_text),
            modifications: Vec::new(),
            duration: Duration::from_type(DurationType::Zero),
            placement: Drawn(None),
            frame: None,
        })
    }

    /// MusicXML numbers inversions from zero and gives an explicit bass precedence.
    pub fn apply_inversion(&mut self, inversion: usize) -> Result<()> {
        if inversion > 0 && self.bass.is_none() && !self.is_no_chord() {
            let pitches = realize::root_position(&self.root, &self.kind, &self.modifications)?;
            self.bass = pitches.into_iter().nth(inversion);
        }
        Ok(())
    }

    pub(crate) fn frame(&self) -> Option<&str> {
        self.frame.as_deref()
    }

    pub(crate) fn set_frame(&mut self, frame: String) {
        self.frame = Some(frame);
    }

    /// Whether this says nothing sounds: music21's `NoChord`.
    pub fn is_no_chord(&self) -> bool {
        self.kind == "none"
    }

    /// How the kind is written where a score says, as `M` for a major
    /// triad: music21's `chordKindStr`.
    pub fn kind_text(&self) -> Option<&str> {
        self.kind_text.0.as_deref()
    }

    /// Says which side of the staff the symbol is written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// A written harmony symbol takes no time in the voice.
    pub fn duration(&self) -> &Duration {
        &self.duration
    }

    /// Returns the original chord-symbol figure.
    pub fn figure(&self) -> &str {
        &self.figure
    }

    /// Returns the root pitch.
    pub fn root(&self) -> &Pitch {
        &self.root
    }

    /// Returns the slash bass pitch, if one was supplied.
    pub fn bass(&self) -> Option<&Pitch> {
        self.bass.as_ref()
    }

    /// The degrees added to, taken from or altered in the kind: music21's
    /// `chordStepModifications`, in document order.
    pub fn chord_step_modifications(&self) -> &[ChordStepModification] {
        &self.modifications
    }

    /// Adds a chord-step modification, which the next realization applies:
    /// music21's `addChordStepModification`. One already there is not added
    /// twice.
    pub fn add_chord_step_modification(&mut self, modification: ChordStepModification) {
        if !self.modifications.contains(&modification) {
            self.modifications.push(modification);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/chordsymbol/mod.rs"]
mod tests;
