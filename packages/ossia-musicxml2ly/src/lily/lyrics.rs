//! Named voices are written in measure-sized blocks. A verse needs one
//! continuous Lyrics context, even where its voice rests or disappears.
use super::{
    Result, Stream, StreamElement, StreamKind, Syllabic, TieType, scaled_duration, string_literal,
};
use crate::notation::Lyric;
use std::collections::BTreeMap;

pub(super) fn attached(element: &StreamElement) -> Option<(Option<TieType>, &[Lyric])> {
    let (tie, lyrics) = match element {
        StreamElement::Note(n) => (n.tie(), n.lyrics()),
        StreamElement::Chord(c) => (c.tie(), c.lyrics()),
        StreamElement::Unpitched(n) => (n.written().tie(), n.written().lyrics()),
        StreamElement::PercussionChord(c) => (c.written().tie(), c.written().lyrics()),
        _ => return None,
    };
    Some((tie.map(|t| t.tie_type()), lyrics))
}

#[derive(Default)]
struct Verse {
    music: String,
    end: f64,
    has_extender: bool,
}

impl Verse {
    fn push(&mut self, at: f64, length: f64, lyric: &Lyric) -> Result<()> {
        if at > self.end + 1e-9 {
            self.music
                .push_str(&format!("\\skip {} ", scaled_duration(at - self.end)?));
        }
        self.music.push_str(&string_literal(&lyric.text()));
        self.music.push_str(&scaled_duration(length)?);
        if matches!(lyric.syllabic(), Syllabic::Begin | Syllabic::Middle) {
            self.music.push_str(" --");
        }
        if lyric.extend {
            self.has_extender = true;
            self.music.push_str(" __");
        }
        self.music.push(' ');
        self.end = at + length;
        Ok(())
    }
}

pub(super) fn voice_tracks(part: &Stream, staff: Option<usize>) -> Result<Vec<String>> {
    let mut verses = BTreeMap::<_, Verse>::new();
    for bar in part.events() {
        let StreamElement::Stream(measure) = bar.element() else {
            continue;
        };
        for event in measure.events() {
            let StreamElement::Stream(voice) = event.element() else {
                continue;
            };
            if voice.kind() != StreamKind::Voice {
                continue;
            }
            for note in voice.events() {
                // Explicit text can be written even on a tied continuation.
                let Some((_, lyrics)) = attached(note.element()) else {
                    continue;
                };
                for lyric in lyrics {
                    if lyric.text().is_empty() {
                        continue;
                    }
                    let verse = verses.entry((voice.id(), lyric.number())).or_default();
                    verse.push(
                        bar.offset() + event.offset() + note.offset(),
                        note.element().quarter_length(),
                        lyric,
                    )?;
                }
            }
        }
    }
    Ok(verses
        .into_iter()
        .map(|((voice, _), verse)| {
            // Explicit durations place the syllables. LilyPond also needs a
            // voice to find the noteheads that bound each lyric extender.
            let association = match voice {
                Some(id) if verse.has_extender => {
                    format!("\\set associatedVoice = {} ", super::voice_id(staff, id))
                }
                _ => String::new(),
            };
            format!(
                "\\new Lyrics \\lyricmode {{ {association}{}}} ",
                verse.music
            )
        })
        .collect())
}
