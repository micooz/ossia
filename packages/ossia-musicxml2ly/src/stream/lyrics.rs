//! The lyrics sung in a stream, gathered by their number: music21's
//! `Stream.lyrics`.

use std::collections::BTreeMap;

use super::{Stream, StreamElement, StreamKind, leaf_count};
use crate::defaults::{FloatType, IntegerType};
use crate::notation::{Lyric, TieType};

/// What stands at one note's place in a line of lyrics: music21's
/// `RecursiveLyricList`.
#[derive(Clone, Debug, PartialEq)]
pub enum SungLyric {
    /// The lyric the note carries under this number.
    Lyric(Lyric),
    /// A note carrying no lyric under this number, which keeps its place
    /// in the line so that the lyrics stay level with the notes.
    Unsung,
    /// What a nested stream answered, where the search recursed into it.
    Nested(Vec<SungLyric>),
}

/// Where a lyric of a line is sung, for a caller holding something of its
/// own beside each element: [`SungLyric`] said in positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SungPlace {
    /// The position among [`Stream::leaves`] of the note singing it,
    /// counted from the stream asked.
    pub position: usize,
    /// Which of that note's lyrics it is.
    pub index: usize,
}

/// [`SungLyric`] said in positions: what stands at one note's place in a
/// line of lyrics, for a caller that keeps the objects it read the stream
/// from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SungAt {
    /// The lyric sung there, by where it is.
    Lyric(SungPlace),
    /// A note carrying no lyric under this number, which keeps its place.
    Unsung,
    /// What a nested stream answered, its positions counted from the
    /// stream asked rather than from the nested one.
    Nested(Vec<SungAt>),
}

/// How a stream's lyrics are gathered: music21's `lyrics` keywords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LyricsOptions {
    /// Whether the notes of a measure are read as though the measure were
    /// not there: `ignoreBarlines`, which music21 takes as true, so that
    /// lyrics are gathered through the measures of a part without asking
    /// to recurse.
    pub ignore_barlines: bool,
    /// Whether every nested stream is read, each answering a list of its
    /// own inside its holder's: `recurse`.
    pub recurse: bool,
    /// Whether a note continuing a tie is passed over, as the syllable
    /// was sung at the note that started it: `skipTies`.
    pub skip_ties: bool,
}

impl Default for LyricsOptions {
    /// music21's own defaults: measures read through, nothing else
    /// recursed, and tied notes counted.
    fn default() -> Self {
        Self {
            ignore_barlines: true,
            recurse: false,
            skip_ties: false,
        }
    }
}

impl Stream {
    /// The lyrics sung in this stream, gathered by the number each is sung
    /// under: music21's `lyrics`.
    ///
    /// Each number's line has one place for every note read, holding the
    /// lyric sung there or [`SungLyric::Unsung`] where that note sings
    /// nothing under that number, so the lines stay level with the notes.
    /// A number first met partway through is padded with the notes before
    /// it, as music21 pads it.
    ///
    /// ```
    /// use music21::stream::{LyricsOptions, SungLyric};
    /// use music21::notation::Lyric;
    /// use music21::{Note, Stream};
    ///
    /// let mut line = Stream::new();
    /// for (name, word) in [("C4", "this"), ("D4", "is"), ("E4", "sung")] {
    ///     let mut note = Note::from_name(name)?;
    ///     note.lyrics_mut().push(Lyric::new(word));
    ///     line.push(note);
    /// }
    ///
    /// let sung = line.lyrics(&LyricsOptions::default());
    /// let words: Vec<String> = sung[&1]
    ///     .iter()
    ///     .map(|sung| match sung {
    ///         SungLyric::Lyric(lyric) => lyric.text(),
    ///         _ => String::new(),
    ///     })
    ///     .collect();
    /// assert_eq!(words, ["this", "is", "sung"]);
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn lyrics(&self, options: &LyricsOptions) -> BTreeMap<IntegerType, Vec<SungLyric>> {
        let leaves = self.leaves();
        self.lyric_positions(options)
            .into_iter()
            .map(|(number, line)| (number, read_line(&line, &leaves)))
            .collect()
    }

    /// [`Stream::lyrics`] in positions: each line with, for every note
    /// read, where the lyric sung there stands.
    ///
    /// music21 hands back the `Lyric` objects the notes carry, so a caller
    /// keeping an object per element -- a binding keeping what it read the
    /// stream from -- answers with the note's own lyric by looking it up at
    /// that position among [`Stream::leaves`].
    pub fn lyric_positions(&self, options: &LyricsOptions) -> BTreeMap<IntegerType, Vec<SungAt>> {
        let mut lines: BTreeMap<IntegerType, Vec<SungAt>> = BTreeMap::new();
        let mut read = 0;
        self.gather_lyrics(0, options, &mut lines, &mut read);
        lines
    }

    /// The walk itself, `base` being the position of this stream's first
    /// leaf among the leaves of the stream asked.
    fn gather_lyrics(
        &self,
        base: usize,
        options: &LyricsOptions,
        lines: &mut BTreeMap<IntegerType, Vec<SungAt>>,
        read: &mut usize,
    ) {
        let mut place = base;
        for event in self.events() {
            match event.element() {
                StreamElement::Stream(inner)
                    if options.ignore_barlines && inner.kind() == StreamKind::Measure =>
                {
                    // music21 reads a measure's notes as if the measure
                    // were not there, and its own notes alone -- not those
                    // of a voice inside it.
                    let mut inner_place = place;
                    for inner_event in inner.events() {
                        if is_sung_by(inner_event.element()) {
                            take(inner_place, inner_event.element(), options, lines, read);
                        }
                        inner_place += leaf_count(inner_event.element());
                    }
                }
                StreamElement::Stream(inner) if options.recurse => {
                    // The nested stream's own lines, counted from here, so
                    // every position means the same thing.
                    let mut nested = BTreeMap::new();
                    let mut nested_read = 0;
                    inner.gather_lyrics(place, options, &mut nested, &mut nested_read);
                    for (number, line) in nested {
                        lines.entry(number).or_default().push(SungAt::Nested(line));
                    }
                }
                element if is_sung_by(element) => take(place, element, options, lines, read),
                // Anything else says nothing about the lyrics, and a
                // nested stream nobody asked to read is left alone.
                _ => {}
            }
            place += leaf_count(event.element());
        }
    }
}

/// One line's lyrics, read off the leaves the positions name.
fn read_line(line: &[SungAt], leaves: &[(FloatType, &StreamElement)]) -> Vec<SungLyric> {
    line.iter()
        .map(|sung| match sung {
            SungAt::Lyric(place) => match lyrics_of(leaves[place.position].1).get(place.index) {
                Some(lyric) => SungLyric::Lyric(lyric.clone()),
                None => SungLyric::Unsung,
            },
            SungAt::Unsung => SungLyric::Unsung,
            SungAt::Nested(inner) => SungLyric::Nested(read_line(inner, leaves)),
        })
        .collect()
}

/// Whether an element is one that carries lyrics: music21 reads the
/// `NotRest`s, so a rest sings nothing and keeps no place.
fn is_sung_by(element: &StreamElement) -> bool {
    element.is_instance("NotRest")
}

/// The lyrics one element carries.
fn lyrics_of(element: &StreamElement) -> &[Lyric] {
    match element {
        StreamElement::Note(note) => note.lyrics(),
        StreamElement::Chord(chord) => chord.lyrics(),
        StreamElement::ChordSymbol(symbol) => symbol.lyrics(),
        StreamElement::Unpitched(stroke) => stroke.written().lyrics(),
        StreamElement::PercussionChord(chord) => chord.written().lyrics(),
        _ => &[],
    }
}

/// Whether a note continues a tie, which `skip_ties` passes over: music21
/// keeps the note that starts one and the note that carries none.
fn continues_a_tie(element: &StreamElement) -> bool {
    let tie = match element {
        StreamElement::Note(note) => note.tie(),
        StreamElement::Chord(chord) => chord.tie(),
        StreamElement::Unpitched(stroke) => stroke.written().tie(),
        StreamElement::PercussionChord(chord) => chord.written().tie(),
        _ => None,
    };
    tie.is_some_and(|tie| tie.tie_type() != TieType::Start)
}

/// Takes one note's lyrics into the lines, every other line taking a place
/// of its own so they stay level: music21's `appendLyricsFromNote`.
fn take(
    place: usize,
    element: &StreamElement,
    options: &LyricsOptions,
    lines: &mut BTreeMap<IntegerType, Vec<SungAt>>,
    read: &mut usize,
) {
    if options.skip_ties && continues_a_tie(element) {
        return;
    }
    let sung = lyrics_of(element);
    if sung.is_empty() {
        for line in lines.values_mut() {
            line.push(SungAt::Unsung);
        }
        *read += 1;
        return;
    }
    let mut taken: Vec<IntegerType> = Vec::new();
    for (index, lyric) in sung.iter().enumerate() {
        // A number first met now starts level with the notes before it.
        lines
            .entry(lyric.number())
            .or_insert_with(|| vec![SungAt::Unsung; *read])
            .push(SungAt::Lyric(SungPlace {
                position: place,
                index,
            }));
        taken.push(lyric.number());
    }
    for (number, line) in &mut *lines {
        if !taken.contains(number) {
            line.push(SungAt::Unsung);
        }
    }
    *read += 1;
}
