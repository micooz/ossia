use super::*;

impl Chord {
    /// Which way the chord's own stem points.
    pub fn stem_direction(&self) -> StemDirection {
        self.stem_direction
    }

    /// Sets which way it points.
    pub fn set_stem_direction(&mut self, direction: StemDirection) {
        self.stem_direction = direction;
    }

    /// The beams joining the chord's flags to its neighbours'.
    pub fn beams(&self) -> &Beams {
        &self.beams
    }

    /// Replaces those beams.
    pub fn set_beams(&mut self, beams: Beams) {
        self.beams = beams;
    }

    /// The tie of the first note that carries one: music21's chord-level
    /// `tie`.
    pub fn tie(&self) -> Option<&Tie> {
        self.notes.iter().find_map(Note::tie)
    }

    /// The fermatas, ornaments and arpeggios written on the chord as a
    /// whole: music21's `expressions`.
    pub fn expressions(&self) -> &[crate::expressions::Expression] {
        &self.expressions
    }

    /// The same, to be changed.
    pub fn expressions_mut(&mut self) -> &mut Vec<crate::expressions::Expression> {
        &mut self.expressions
    }

    /// How the chord is played: music21's `articulations`, where a
    /// fingering is one note's and anything else the whole chord's.
    pub fn articulations(&self) -> &[crate::articulations::Articulation] {
        &self.articulations
    }

    /// The same, to be changed.
    pub fn articulations_mut(&mut self) -> &mut Vec<crate::articulations::Articulation> {
        &mut self.articulations
    }

    /// The syllables sung on the chord, kept on its first note as music21
    /// keeps them on the chord itself.
    pub fn lyrics(&self) -> &[Lyric] {
        self.notes.first().map_or(&[], Note::lyrics)
    }
}
