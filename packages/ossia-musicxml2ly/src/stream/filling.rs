//! Filling a stream from another, stretching what it holds, and emptying
//! it: music21's `Stream.extendDuration`, `mergeElements` and `cloneEmpty`.

use super::editing::map_duration;
use super::{Stream, StreamKind};
use crate::defaults::FloatType;
use crate::duration::Duration;
use crate::error::Result;
use crate::makenotation::op_frac;

impl Stream {
    /// A copy of the stream with each element of a class stretched to
    /// where the next one starts: music21's `extendDuration`.
    ///
    /// The last one reaches the end of the stream. Elements of other
    /// classes are left alone and do not break the run, so a dynamic
    /// standing between two notes does not stop the first note reaching
    /// the second.
    ///
    /// Only what the crate gives a length to is stretched: a note, a rest,
    /// a chord or a chord symbol. music21 would stretch any element, since
    /// everything there carries a duration -- `extendDuration(Dynamic)`
    /// gives the dynamic a length -- where the crate keeps the marks that
    /// say what is in force from a point timeless. Asking for one of those
    /// classes leaves the stream as it stands.
    ///
    /// ```
    /// use music21::{Dynamic, Note, Stream};
    ///
    /// let mut line = Stream::new();
    /// for place in [0.0, 10.0, 20.0] {
    ///     line.insert(place, Note::from_name("C4")?);
    /// }
    /// line.insert(15.0, Dynamic::new("ff"));
    ///
    /// let stretched = line.extend_duration(&["GeneralNote"])?;
    /// let lengths: Vec<f64> = stretched
    ///     .notes()
    ///     .iter()
    ///     .map(|(_, note)| note.quarter_length())
    ///     .collect();
    /// // Ten to the next note, ten again past the dynamic, and the last
    /// // keeps the length it came with to the end of the stream.
    /// assert_eq!(lengths, [10.0, 10.0, 1.0]);
    /// # Ok::<(), music21::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A length no written value can be made of.
    pub fn extend_duration(&self, classes: &[&str]) -> Result<Stream> {
        let mut out = self.clone();
        // music21 reads the whole length before stretching anything.
        let total = out.end_offset();
        let places: Vec<usize> = out
            .events()
            .iter()
            .enumerate()
            .filter(|(_, event)| {
                classes
                    .iter()
                    .any(|class| event.element().is_instance(class))
            })
            .map(|(place, _)| place)
            .collect();
        for pair in places.windows(2) {
            let span = op_frac(out.events()[pair[1]].offset() - out.events()[pair[0]].offset());
            out.stretch(pair[0], span)?;
        }
        if let Some(&last) = places.last() {
            let span = op_frac(total - out.events()[last].offset());
            out.stretch(last, span)?;
        }
        Ok(out)
    }

    /// Writes one element's length, giving it one where it has none:
    /// music21's elements all carry a duration, and `extendDuration`
    /// writes to it.
    fn stretch(&mut self, place: usize, quarter_length: FloatType) -> Result<()> {
        let element = self.events[place].element_mut();
        map_duration(element, &mut |_| Duration::new(quarter_length).map(Some))
    }

    /// Takes in everything another stream holds, each at the offset it
    /// stands at there: music21's `mergeElements`.
    ///
    /// With `classes`, only the elements answering to one of those music21
    /// class names come. music21 stores the other stream's own objects in
    /// both streams; a crate stream owns what it holds, so they are
    /// copied.
    ///
    /// ```
    /// use music21::{Note, Stream};
    ///
    /// let mut from = Stream::new();
    /// from.insert(0.0, Note::from_name("F#4")?);
    /// from.insert(1.0, Note::from_name("G4")?);
    ///
    /// let mut into = Stream::new();
    /// into.merge_elements(&from, None);
    /// assert_eq!(into.len(), 2);
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn merge_elements(&mut self, other: &Stream, classes: Option<&[&str]>) {
        for event in other.events() {
            let wanted = classes.is_none_or(|classes| {
                classes
                    .iter()
                    .any(|class| event.element().is_instance(class))
            });
            if wanted {
                self.insert(event.offset(), event.element().clone());
            }
        }
    }

    /// A stream like this one holding nothing: music21's `cloneEmpty`.
    ///
    /// It is of the same kind and carries what music21's `mergeAttributes`
    /// copies: the id -- and only where one was given, music21 leaving an
    /// object's own address behind, which a crate stream has nothing of --
    /// whether the stream is at sounding pitch, a measure's number, suffix
    /// and padding, and a part's name and abbreviation. Nothing else
    /// comes: not the metadata, the barlines or the spanners, which
    /// [`Stream::template`](Self::template) keeps.
    ///
    /// ```
    /// use music21::{Note, Stream, StreamKind};
    ///
    /// let mut part = Stream::with_kind(StreamKind::Part);
    /// part.set_id(Some("hi".to_string()));
    /// part.set_name(Some("Flute".to_string()));
    /// part.insert(0.0, Note::from_name("C4")?);
    ///
    /// let empty = part.clone_empty();
    /// assert_eq!(empty.kind(), StreamKind::Part);
    /// assert_eq!(empty.id(), Some("hi"));
    /// assert_eq!(empty.name(), Some("Flute"));
    /// assert!(empty.is_empty());
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn clone_empty(&self) -> Stream {
        let mut empty = Stream::with_kind(self.kind());
        empty.labels.id = self.labels.id.clone();
        empty.labels.at_sounding_pitch = self.labels.at_sounding_pitch;
        match self.kind() {
            StreamKind::Measure => {
                empty.labels.number = self.labels.number;
                empty.labels.number_suffix = self.labels.number_suffix.clone();
                empty.labels.padding_left = self.labels.padding_left;
                empty.labels.padding_right = self.labels.padding_right;
            }
            StreamKind::Part | StreamKind::PartStaff => {
                empty.labels.name = self.labels.name.clone();
                empty.labels.abbreviation = self.labels.abbreviation.clone();
            }
            _ => {}
        }
        empty
    }
}
