use super::events::{ticks, Duration, Event, Fraction, Id, RawNote, RawSound, Sound, Tick};
use super::tablature::{positions, TabPosition};
use super::{invalid_events, Result};
use crate::marks::{add_articulation, Mark};
use crate::slurs::Slurs;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug)]
pub(super) struct Head {
    pub sound: Sound,
    pub parenthesized: bool,
    pub tab: Option<TabPosition>,
    pub force: bool,
    pub cautionary: bool,
    pub tie_start: bool,
    pub tie_stop: bool,
    pub articulations: Vec<Mark>,
}

#[derive(Debug)]
pub(super) struct Lyric {
    pub verse: usize,
    pub syllabic: &'static str,
    pub text: Option<String>,
    pub extend: Option<&'static str>,
}

#[derive(Debug)]
pub(super) struct Note {
    pub stem: Option<i8>,
    pub duration: Tick,
    pub written: Duration,
    pub heads: Vec<Head>,
    pub measure_rest: bool,
    pub grace: Option<bool>,
    pub slurs: Vec<(u8, &'static str)>,
    pub tuplet: Option<(u32, u32)>,
    pub tuplet_start: bool,
    pub tuplet_stop: bool,
    pub lyrics: Vec<Lyric>,
    pub articulations: Vec<Mark>,
    pub tremolo: Option<u32>,
    pub beams: Vec<Beam>,
    pub arpeggio: Option<i8>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Beam {
    Begin,
    Continue,
    End,
    #[serde(rename = "forward hook")]
    ForwardHook,
    #[serde(rename = "backward hook")]
    BackwardHook,
}

impl Beam {
    pub fn xml_text(&self) -> &'static str {
        match self {
            Self::Begin => "begin",
            Self::Continue => "continue",
            Self::End => "end",
            Self::ForwardHook => "forward hook",
            Self::BackwardHook => "backward hook",
        }
    }
}

impl Note {
    pub(super) fn new(duration: Tick, written: Duration, measure_rest: bool) -> Self {
        Self {
            stem: None,
            duration,
            written,
            heads: Vec::new(),
            measure_rest,
            grace: None,
            slurs: Vec::new(),
            tuplet: None,
            tuplet_start: false,
            tuplet_stop: false,
            lyrics: Vec::new(),
            articulations: Vec::new(),
            tremolo: None,
            beams: Vec::new(),
            arpeggio: None,
        }
    }

    pub fn measure_rest(duration: Tick) -> Self {
        Self::new(duration, Duration(Fraction(1, 1), 0, 0), true)
    }
}

#[derive(Debug, Default)]
pub(super) struct Voice {
    pub notes: BTreeMap<Tick, Note>,
    pub graces: BTreeMap<Tick, Vec<(Tick, Note)>>,
    pub staff_changes: BTreeMap<(Tick, Tick), usize>,
}

impl Voice {
    pub fn staff_at(&self, time: Tick, grace: Tick, home_staff: usize) -> usize {
        self.staff_changes
            .range(..=(time, grace))
            .next_back()
            .map_or(home_staff, |(_, &staff)| staff)
    }
}

pub(super) fn build_voice(
    events: &[&Event],
    scale: i64,
    source: &str,
    tab: bool,
    recover: bool,
    warnings: &mut crate::Warnings<'_>,
) -> Result<Voice> {
    let mut frames = BTreeMap::<(Tick, Tick), Vec<&Event>>::new();
    for event in events {
        // LilyPond can announce a metered tuplet boundary during the grace
        // timestep at that beat. Apply it to the metered notes.
        let grace = match event.kind.as_str() {
            "tuplet" | "tuplet-end" => 0,
            _ => event.grace,
        };
        frames.entry((event.time, grace)).or_default().push(event);
    }

    let mut voice = Voice::default();
    let mut slurs = Slurs::new(source, recover);
    let mut pending_ties = Vec::new();
    let mut tuplet = None;
    let mut last_note = None;
    for ((time, grace), frame) in frames {
        let mut positions = positions(&frame, source)?;
        for event in frame.iter().filter(|event| event.kind == "tuplet-end") {
            let (end, _, _, _) = tuplet
                .take()
                .ok_or_else(|| event.fail(source, "an orphaned tuplet end"))?;
            if end != time {
                return Err(event.fail(source, "an inconsistent tuplet end"));
            }
            voice
                .notes
                .get_mut(&last_note.ok_or_else(invalid_events)?)
                .ok_or_else(invalid_events)?
                .tuplet_stop = true;
        }
        let mut tuplet_start = false;
        for event in frame.iter().filter(|event| event.kind == "tuplet") {
            let (normal, actual, length): (u32, u32, Fraction) = event.fields()?;
            if tuplet.is_some() {
                return Err(event.fail(source, "nested tuplets"));
            }
            let length = ticks(length, scale)?;
            if normal == 0 || actual == 0 || length <= 0 {
                return Err(invalid_events());
            }
            tuplet = Some((
                time.checked_add(length).ok_or_else(invalid_events)?,
                actual,
                normal,
                *event,
            ));
            tuplet_start = true;
        }

        // Use resolved spanner endpoints. A raw tie on a chord can be
        // unmatched, cover just one unison, or end on a grace note.
        let mut glisses = crate::marks::glissandi(&frame, warnings)?;
        let mut ties = HashMap::new();
        for event in frame
            .iter()
            .filter(|e| matches!(e.kind.as_str(), "tied-head" | "tied-stop"))
        {
            let (sound,): (RawSound,) = event.fields()?;
            let (start, stop) = ties
                .entry((sound, &event.position))
                .or_insert((false, false));
            if event.kind == "tied-head" {
                *start = true;
            } else {
                *stop = true;
            }
        }
        let mut note = None::<Note>;
        let mut representative = None;
        for event in &frame {
            match event.kind.as_str() {
                "note" => {
                    let RawNote(
                        sound,
                        written,
                        slash,
                        force,
                        cautionary,
                        articulations,
                        parenthesized,
                    ) = event.fields()?;
                    let key = (sound, &event.position);
                    let (tie_start, tie_stop) = ties.remove(&key).unwrap_or_default();
                    let lines = glisses.remove(&key).unwrap_or_default();
                    let sound = key.0.resolve(event, source)?;
                    representative = Some(*event);
                    let mut candidate = Note::new(ticks(written.0, scale)?, written, false);
                    candidate.grace = (grace != 0).then_some(slash);
                    let note = note.get_or_insert(candidate);
                    if note.written != written
                        || note.measure_rest
                        || note.grace != (grace != 0).then_some(slash)
                    {
                        return Err(event.fail(source, "overlapping notes in a single voice"));
                    }
                    let mut head = Head {
                        parenthesized,
                        tab: match &sound {
                            Sound::Pitch(pitch) => positions.remove(pitch),
                            Sound::Unpitched(_) => None,
                        },
                        force,
                        cautionary,
                        sound,
                        tie_start,
                        tie_stop,
                        articulations: lines,
                    };
                    if tab && head.tab.is_none() {
                        return Err(
                            event.fail(source, "a tablature note without a string and fret")
                        );
                    }
                    for art in articulations {
                        match art.0.as_str() {
                            "articulation-event" => {
                                add_articulation(&mut head.articulations, &art.2, event, warnings);
                            }
                            "fingering-event" => head.articulations.push(Mark::finger(&art.2)?),
                            "slur-event" | "phrasing-slur-event" => {
                                slurs.apply(note, event, &art.0, art.1, art.3)?
                            }
                            _ => {}
                        }
                    }
                    note.heads.push(head);
                }
                "rest" | "measure-rest" => {
                    let (written,): (Duration,) = event.fields()?;
                    if note.is_some() {
                        return Err(event.fail(source, "overlapping rests in a single voice"));
                    }
                    representative = Some(*event);
                    note = Some(Note::new(
                        ticks(written.0, scale)?,
                        written,
                        event.kind == "measure-rest",
                    ));
                }
                "repeat-tie-event" => return Err(event.fail(source, "explicit repeat ties")),
                _ => {}
            }
        }
        if !positions.is_empty() || !glisses.is_empty() {
            return Err(invalid_events());
        }

        if let Some(ref mut note) = note {
            let event = representative.ok_or_else(invalid_events)?;
            if !ties.is_empty() {
                return Err(event.fail(source, "a tie without a matching note head"));
            }
            if note.duration <= 0 {
                return Err(event.fail(source, "a nonpositive note duration"));
            }
            // A resolved LilyPond tie may skip an intervening note
            // (tieWaitForNote). Only adjacent, matching heads can be joined.
            for head in note.heads.iter().filter(|h| h.tie_stop) {
                let index = pending_ties
                    .iter()
                    .position(|(sound, t, g)| sound == &head.sound && *t == time && *g == grace)
                    .ok_or_else(|| event.fail(source, "a non-adjacent tie"))?;
                pending_ties.swap_remove(index);
            }
            if !pending_ties.is_empty() {
                return Err(event.fail(source, "a non-adjacent tie"));
            }
            for head in note.heads.iter().filter(|h| h.tie_start) {
                let (end, offset) = if grace == 0 {
                    (
                        time.checked_add(note.duration).ok_or_else(invalid_events)?,
                        0,
                    )
                } else {
                    (
                        time,
                        grace
                            .checked_add(note.duration)
                            .ok_or_else(invalid_events)?,
                    )
                };
                pending_ties.push((head.sound.clone(), end, offset));
            }
            if grace == 0 {
                if let Some((end_of_tuplet, actual, normal, _)) = tuplet {
                    if time.checked_add(note.duration).ok_or_else(invalid_events)? > end_of_tuplet
                        || note.measure_rest
                    {
                        return Err(event.fail(source, "a note crossing a tuplet boundary"));
                    }
                    note.tuplet = Some((actual, normal));
                    note.tuplet_start = tuplet_start;
                }
            }
            for annotation in &frame {
                match annotation.kind.as_str() {
                    "slur-event" | "phrasing-slur-event" => {
                        let (direction, id): (i8, String) = annotation.fields()?;
                        slurs.apply(note, annotation, &annotation.kind, direction, id)?;
                    }
                    "articulation-event" => {
                        let (name,): (String,) = annotation.fields()?;
                        add_articulation(&mut note.articulations, &name, annotation, warnings);
                    }
                    "fingering-event" => {
                        let (digit,): (u8,) = annotation.fields()?;
                        note.articulations.push(Mark::Finger(digit));
                    }
                    "tremolo-event" => {
                        let (value,): (u32,) = annotation.fields()?;
                        let division = value.checked_ilog2().ok_or_else(invalid_events)?;
                        let lines = division
                            .checked_sub(i32::from(note.written.1).max(2) as u32)
                            .filter(|lines| (1..=8).contains(lines))
                            .ok_or_else(|| annotation.fail(source, "this tremolo value"))?;
                        note.tremolo = Some(lines);
                    }
                    "stem-direction" => {
                        let (direction,): (i8,) = annotation.fields()?;
                        note.stem = Some(direction);
                    }
                    "beam" => {
                        let (beams,): (Vec<Beam>,) = annotation.fields()?;
                        if !note.beams.is_empty() || beams.len() > 8 {
                            return Err(event.fail(source, "overlapping or invalid beams"));
                        }
                        note.beams = beams;
                    }
                    "arpeggio" => {
                        let (direction,): (i8,) = annotation.fields()?;
                        note.arpeggio = Some(direction);
                    }
                    _ => {}
                }
            }
        } else {
            for event in &frame {
                match event.kind.as_str() {
                    "fingering-event" | "articulation-event" => {
                        warnings.omit(event, &format!("{} without a note anchor", event.kind))
                    }
                    "tie-event" => return Err(event.fail(source, "a tie without a note anchor")),
                    "slur-event" | "phrasing-slur-event" => {
                        slurs.omit(event, "a slur without a note anchor")?
                    }
                    _ => {}
                }
            }
        }
        if let Some(note) = note {
            if note.grace.is_some() {
                voice.graces.entry(time).or_default().push((grace, note));
                continue;
            }
            if let Some((start, previous)) = voice.notes.last_key_value() {
                if start
                    .checked_add(previous.duration)
                    .ok_or_else(invalid_events)?
                    > time
                {
                    return Err(representative
                        .ok_or_else(invalid_events)?
                        .fail(source, "overlapping durations in a single voice"));
                }
            }
            last_note = Some(time);
            voice.notes.insert(time, note);
        }
    }
    if let Some((_, _, _, event)) = tuplet {
        return Err(event.fail(source, "an unclosed tuplet"));
    }
    if !pending_ties.is_empty() {
        return Err(super::unsupported(source, &[], "a non-adjacent tie"));
    }
    slurs.finish(&mut voice, warnings)?;
    crate::marks::trill_lines(&mut voice, events, warnings)?;
    for time in voice.graces.keys() {
        if !voice.notes.contains_key(time) {
            let event = events
                .iter()
                .find(|event| event.time == *time && event.grace != 0 && event.kind == "note")
                .ok_or_else(invalid_events)?;
            return Err(event.fail(
                source,
                "a grace group without a following note at the same beat",
            ));
        }
    }
    Ok(voice)
}

#[derive(Default)]
struct Syllable<'a> {
    text: Option<&'a Event>,
    hyphen: bool,
    extender: bool,
}

pub(super) fn attach_lyrics(
    streams: BTreeMap<Id, Vec<&Event>>,
    voices: &mut BTreeMap<Id, Voice>,
    source: &str,
) -> Result<()> {
    let mut verse_count = HashMap::<Id, usize>::new();
    for events in streams.values() {
        let mut syllables = BTreeMap::<Tick, Syllable<'_>>::new();
        let mut target = None;
        for event in events {
            if event.grace != 0 {
                return Err(event.fail(source, "lyrics attached to grace notes"));
            }
            let (voice, _): (Id, String) = event.fields()?;
            if voice == 0 || target.is_some_and(|id| id != voice) {
                return Err(event.fail(source, "lyrics without one identifiable melody voice"));
            }
            target = Some(voice);
            let syllable = syllables.entry(event.time).or_default();
            match event.kind.as_str() {
                "lyric-event" if syllable.text.is_none() => syllable.text = Some(event),
                "hyphen-event" => syllable.hyphen = true,
                "extender-event" => syllable.extender = true,
                _ => return Err(event.fail(source, "multiple syllables at one note in one verse")),
            }
        }
        let Some(id) = target else { continue };
        let voice = voices.get_mut(&id).ok_or_else(|| {
            events[0].fail(source, "lyrics associated with a nonexportable voice")
        })?;
        let verse = verse_count.entry(id).and_modify(|n| *n += 1).or_insert(1);
        let mut within_word = false;
        let mut syllables = syllables.into_iter().peekable();
        while let Some((time, syllable)) = syllables.next() {
            let Some(event) = syllable.text else {
                return Err(events[0].fail(source, "a lyric continuation without an anchor"));
            };
            let (_, text): (Id, String) = event.fields()?;
            let note = voice
                .notes
                .get_mut(&time)
                .filter(|note| !note.heads.is_empty())
                .ok_or_else(|| event.fail(source, "a lyric syllable without a matching note"))?;
            let syllabic = match (within_word, syllable.hyphen) {
                (false, false) => "single",
                (false, true) => "begin",
                (true, true) => "middle",
                (true, false) => "end",
            };
            within_word = syllable.hyphen;
            note.lyrics.push(Lyric {
                verse: *verse,
                syllabic,
                text: Some(text),
                extend: syllable.extender.then_some("start"),
            });
            if syllable.extender {
                let next_syllable = syllables.peek().map_or(Tick::MAX, |(time, _)| *time);
                let mut melisma = voice
                    .notes
                    .range_mut(time.saturating_add(1)..next_syllable)
                    .map(|(_, note)| note)
                    .take_while(|note| !note.heads.is_empty())
                    .peekable();
                while let Some(note) = melisma.next() {
                    let kind = if melisma.peek().is_some() {
                        "continue"
                    } else {
                        "stop"
                    };
                    note.lyrics.push(Lyric {
                        verse: *verse,
                        syllabic: "",
                        text: None,
                        extend: Some(kind),
                    });
                }
            }
        }
    }
    Ok(())
}
