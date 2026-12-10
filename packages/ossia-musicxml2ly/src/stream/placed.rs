//! An element together with where it stands: music21's sites, answered
//! as a composite rather than stored on the element.
//!
//! music21 keeps on every object a back-reference to each stream holding
//! it, so that `getContextByClass` can walk up to the key or metre in
//! force; that is why its objects are deep-copied so often. Its author
//! would do it differently: "store objects and sites separately and return
//! them as a separate composite object" ("Music21's Mistakes", point 2).
//! [`Stream::placed`] is that composite. The element stays a plain value in
//! the tree; where it sits, and what is in force there, is worked out from
//! the tree when asked.
//!
//! ```text
//!   Score ─┬─ Part 1 ─┬─ Measure 1: KeySignature(-1), C4 …
//!          │          └─ Measure 2: D4 …   ─► Placed { D4, offset 4.0,
//!          │                                     measure offset 0.0,
//!          │                                     key: one flat }
//!          └─ Part 2 ─── Measure 1: E4 …   ─► Placed { E4, key: none }
//! ```

use super::{Stream, StreamElement, StreamKind};
use crate::{
    Duration, Result,
    defaults::{FloatType, IntegerType},
    key::KeySignature,
    meter::TimeSignature,
    tempo::MetronomeMark,
};

/// Which marks a leaf reads: those of its own part, and those held by the
/// stream asked, which stand over every part.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Shared,
    Part(usize),
}

impl Scope {
    fn reaches(self, leaf: Scope) -> bool {
        self == Scope::Shared || self == leaf
    }
}

/// One element of a stream with its place in it: its offset, its offset in
/// the measure holding it and that measure's number, and the key signature,
/// metre and tempo in force where it stands.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    element: &'a StreamElement,
    offset: FloatType,
    measure_offset: Option<FloatType>,
    measure_number: Option<IntegerType>,
    /// Where the element stands in the bar before its meter is applied:
    /// music21's `_getMeasureOffset`, the offset in its measure plus the
    /// measure's padding, or its offset in the stream holding it.
    bar_position: FloatType,
    key_signature: Option<&'a KeySignature>,
    time_signature: Option<&'a TimeSignature>,
    /// The meter's own place in its bar, its padding left out, as music21's
    /// `_getMeasureOffset(includeMeasurePadding=False)` reads it.
    time_signature_position: FloatType,
    metronome_mark: Option<&'a MetronomeMark>,
}

impl<'a> Placed<'a> {
    /// The element itself.
    pub fn element(&self) -> &'a StreamElement {
        self.element
    }

    /// The offset from the start of the stream asked.
    pub fn offset(&self) -> FloatType {
        self.offset
    }

    /// The offset from the start of the measure holding the element, or
    /// `None` outside any measure.
    pub fn measure_offset(&self) -> Option<FloatType> {
        self.measure_offset
    }

    /// The number of the innermost measure holding the element, or `None`
    /// outside any measure: music21's `measureNumber`.
    pub fn measure_number(&self) -> Option<IntegerType> {
        self.measure_number
    }

    /// The key signature in force where the element stands.
    pub fn key_signature(&self) -> Option<&'a KeySignature> {
        self.key_signature
    }

    /// The metre in force where the element stands.
    pub fn time_signature(&self) -> Option<&'a TimeSignature> {
        self.time_signature
    }

    /// The tempo in force where the element stands.
    pub fn metronome_mark(&self) -> Option<&'a MetronomeMark> {
        self.metronome_mark
    }

    /// Where the element falls in the bar of the meter in force: music21's
    /// `getMeasureOffsetOrMeterModulusOffset`. Inside a measure that is its
    /// place in it, padding included; outside one, the meter's bars are
    /// counted on from where the meter stands. `None` with no meter.
    ///
    /// ```text
    ///   3/4 at 0, no measures:  note at 4.0  ->  bar offset 1.0
    ///   4/4 pickup, padding 3:  note at 0.0  ->  bar offset 3.0
    /// ```
    pub fn bar_offset(&self) -> Option<FloatType> {
        let meter = self.time_signature?;
        Some(meter.offset_in_bar(self.bar_position, self.time_signature_position))
    }

    /// The beat the element falls on, counted from 1 with the progress
    /// through it as a fraction: music21's `beat`. `None` with no meter,
    /// where music21 answers `nan`.
    ///
    /// # Errors
    ///
    /// An offset the meter cannot place, where music21 raises.
    pub fn beat(&self) -> Result<Option<FloatType>> {
        self.read_bar(TimeSignature::beat_proportion)
    }

    /// [`Placed::beat`] written as music21's `beatStr` writes it: `2 1/2`.
    ///
    /// # Errors
    ///
    /// As [`Placed::beat`].
    pub fn beat_string(&self) -> Result<Option<String>> {
        self.read_bar(TimeSignature::beat_proportion_string)
    }

    /// How long the beat holding the element is: music21's `beatDuration`.
    /// `None` with no meter, where music21 answers a duration of nothing.
    ///
    /// # Errors
    ///
    /// As [`Placed::beat`].
    pub fn beat_duration(&self) -> Result<Option<Duration>> {
        self.read_bar(TimeSignature::beat_duration_at)
    }

    /// The metrical accent of the element's place: music21's
    /// `beatStrength`, which weighs a place that starts no partition at
    /// half the smallest weight. `None` with no meter.
    ///
    /// # Errors
    ///
    /// As [`Placed::beat`].
    pub fn beat_strength(&self) -> Result<Option<FloatType>> {
        self.read_bar(|meter, offset| meter.accent_weight_with(offset, true, false))
    }

    /// One reading of the meter in force at the element's bar offset.
    fn read_bar<T>(
        &self,
        read: impl Fn(&TimeSignature, FloatType) -> Result<T>,
    ) -> Result<Option<T>> {
        let (Some(meter), Some(offset)) = (self.time_signature, self.bar_offset()) else {
            return Ok(None);
        };
        read(meter, offset).map(Some)
    }
}

/// A leaf as the walk finds it, before its context is looked up.
struct Leaf<'a> {
    element: &'a StreamElement,
    offset: FloatType,
    measure_start: Option<FloatType>,
    measure_number: Option<IntegerType>,
    /// The offset in the stream directly holding it.
    site_offset: FloatType,
    /// The padding of the measure holding it, nothing outside one.
    padding: FloatType,
    scope: Scope,
}

impl Leaf<'_> {
    /// music21's `_getMeasureOffset`: the place in the measure, with or
    /// without the measure's padding, or the place in the stream holding
    /// it outside a measure.
    fn bar_position(&self, padded: bool) -> FloatType {
        let Some(start) = self.measure_start else {
            return self.site_offset;
        };
        let padding = if padded { self.padding } else { 0.0 };
        crate::makenotation::op_frac(self.offset - start + padding)
    }
}

impl Stream {
    /// Every element that is not itself a stream, in [`Stream::leaves`]
    /// order, each with where it stands and what is in force there.
    ///
    /// A mark is in force from its offset on, the last one at or before an
    /// element winning. In a stream holding parts, each part reads its own
    /// marks and those the stream holds directly, never another part's,
    /// which is music21's `getContextByClass` for music written once.
    ///
    /// ```
    /// use music21::{KeySignature, Note, Stream, StreamElement, stream::StreamKind};
    ///
    /// let mut part = Stream::with_kind(StreamKind::Part);
    /// part.insert(0.0, KeySignature::new(-1));
    /// part.insert(0.0, Note::from_name("B-4")?);
    /// let placed = part.placed();
    /// let note = placed
    ///     .iter()
    ///     .find(|placed| matches!(placed.element(), StreamElement::Note(_)))
    ///     .unwrap();
    /// assert_eq!(note.key_signature().map(KeySignature::sharps), Some(-1));
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn placed(&self) -> Vec<Placed<'_>> {
        let parts = self.has_part_like_streams();
        let mut leaves = Vec::new();
        for (index, event) in self.events.iter().enumerate() {
            let StreamElement::Stream(stream) = &event.element else {
                leaves.push(Leaf {
                    element: &event.element,
                    offset: event.offset,
                    measure_start: self.measure_start(0.0),
                    measure_number: self.measure_number(None),
                    site_offset: event.offset,
                    padding: self.measure_padding(),
                    scope: Scope::Shared,
                });
                continue;
            };

            let scope = if parts {
                Scope::Part(index)
            } else {
                Scope::Shared
            };
            let measure_start = self.measure_start(0.0);
            stream.gather(
                event.offset,
                measure_start,
                self.measure_number(None),
                self.measure_padding(),
                scope,
                &mut leaves,
            );
        }

        leaves
            .iter()
            .map(|leaf| {
                let meter = in_force(&leaves, leaf, |element| match element {
                    StreamElement::TimeSignature(meter) => Some(meter),
                    _ => None,
                });
                Placed {
                    element: leaf.element,
                    offset: leaf.offset,
                    measure_offset: leaf.measure_start.map(|start| leaf.offset - start),
                    measure_number: leaf.measure_number,
                    bar_position: leaf.bar_position(true),
                    key_signature: in_force(&leaves, leaf, |element| match element {
                        StreamElement::KeySignature(key) => Some(key),
                        _ => None,
                    })
                    .map(|(_, key)| key),
                    time_signature: meter.map(|(_, meter)| meter),
                    time_signature_position: meter
                        .map_or(0.0, |(mark, _)| mark.bar_position(false)),
                    metronome_mark: in_force(&leaves, leaf, |element| match element {
                        StreamElement::MetronomeMark(mark) => Some(mark),
                        _ => None,
                    })
                    .map(|(_, mark)| mark),
                }
            })
            .collect()
    }

    /// Where a measure starts, when this stream is one starting at `base`.
    fn measure_start(&self, base: FloatType) -> Option<FloatType> {
        (self.kind == StreamKind::Measure).then_some(base)
    }

    /// A measure's number, or `outer`'s for any other stream.
    fn measure_number(&self, outer: Option<IntegerType>) -> Option<IntegerType> {
        match self.kind {
            StreamKind::Measure => Some(self.number()),
            _ => outer,
        }
    }

    /// A measure's padding, nothing for any other stream.
    fn measure_padding(&self) -> FloatType {
        match self.kind {
            StreamKind::Measure => self.padding_left(),
            _ => 0.0,
        }
    }

    fn gather<'a>(
        &'a self,
        base: FloatType,
        measure_start: Option<FloatType>,
        measure_number: Option<IntegerType>,
        padding: FloatType,
        scope: Scope,
        out: &mut Vec<Leaf<'a>>,
    ) {
        // The innermost measure is the one whose place counts.
        let (measure_start, padding) = match self.measure_start(base) {
            Some(start) => (Some(start), self.measure_padding()),
            None => (measure_start, padding),
        };
        let measure_number = self.measure_number(measure_number);
        for event in &self.events {
            let offset = base + event.offset;
            if let StreamElement::Stream(stream) = &event.element {
                stream.gather(offset, measure_start, measure_number, padding, scope, out);
                continue;
            }

            out.push(Leaf {
                element: &event.element,
                offset,
                measure_start,
                measure_number,
                site_offset: event.offset,
                padding,
                scope,
            });
        }
    }
}

/// The last mark of one sort at or before a leaf that the leaf's scope
/// reaches; of two at one offset, the later-listed. A mark of the sort is
/// in force where it stands itself, as music21's `getContextByClass`
/// answers. The mark's own leaf comes with it, for where it stands.
fn in_force<'l, 'a, T>(
    leaves: &'l [Leaf<'a>],
    leaf: &'l Leaf<'a>,
    read: impl Fn(&'a StreamElement) -> Option<&'a T>,
) -> Option<(&'l Leaf<'a>, &'a T)> {
    if let Some(value) = read(leaf.element) {
        return Some((leaf, value));
    }

    let mut found: Option<(&'l Leaf<'a>, &'a T)> = None;
    for mark in leaves {
        if mark.offset > leaf.offset || !mark.scope.reaches(leaf.scope) {
            continue;
        }
        let Some(value) = read(mark.element) else {
            continue;
        };
        if found.is_none_or(|(held, _)| mark.offset >= held.offset) {
            found = Some((mark, value));
        }
    }
    found
}
