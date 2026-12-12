//! MusicXML dynamic marks and their printed placement.

use std::fmt;

use crate::{
    defaults::FloatType,
    display::Drawn,
    notation::Placement,
    style::{StyleValue, TextStyle},
};

/// A dynamic mark and the loudness it stands for.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Dynamic {
    value: String,
    /// A loudness a caller gave, which wins over the mark's own.
    volume_scalar: Option<FloatType>,
    placement: Drawn<Option<Placement>>,
    /// Where it is drawn, as music21's `style` says.
    /// Boxed, as a dynamic is held by value in enums that are mostly small.
    style: Box<TextStyle>,
}

/// Where music21 starts every dynamic off: 36 tenths left of its note and
/// 80 below the top line, which lines it up under a sixteenth.
fn default_style() -> Box<TextStyle> {
    let mut style = TextStyle::default();
    style.absolute_x = Some(StyleValue::Whole(-36));
    style.absolute_y = Some(StyleValue::Whole(-80));
    Box::new(style)
}

impl Dynamic {
    /// A dynamic from its mark. Any text is a mark, as it is upstream; one
    /// music21 has no loudness for sounds at the middle of the range.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            volume_scalar: None,
            placement: Drawn(None),
            style: default_style(),
        }
    }

    /// Says which side of the staff it is written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// The mark as written, `mf`.
    pub fn value(&self) -> &str {
        &self.value
    }
}

impl fmt::Display for Dynamic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.value)
    }
}

#[cfg(test)]
#[path = "../tests/dynamics.rs"]
mod tests;
