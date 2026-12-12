//! Tonics and mode names derived from MusicXML key signatures.

mod keysignature;
pub(crate) use keysignature::KeySignature;

use crate::pitch::Pitch;

/// A resolved key. Only mode names from the signature table can reach LilyPond.
#[derive(Clone, Debug)]
pub struct Key {
    tonic_pitch: Pitch,
    mode: &'static str,
    color: Option<String>,
}

impl Key {
    pub fn set_color(&mut self, color: Option<String>) {
        self.color = color;
    }

    pub fn tonic(&self) -> &Pitch {
        &self.tonic_pitch
    }

    pub fn mode(&self) -> &'static str {
        self.mode
    }
}

#[cfg(test)]
#[path = "../../tests/key/mod.rs"]
mod tests;
