use super::events::{
    ticks, Duration, Event, Fraction, Id, RawNote, RawSound, RawTuplet, Sound, Tick,
};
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

#[derive(serde::Deserialize)]
struct RawSlur(i8, String, #[serde(default)] i8);

#[derive(serde::Deserialize)]
struct RawArticulation(String, #[serde(default)] i8);

#[derive(Debug)]
pub(super) struct Note {
    pub stem: Option<i8>,
    pub rest_position: Option<i8>,
    pub duration: Tick,
    pub written: Duration,
    pub heads: Vec<Head>,
    pub measure_rest: bool,
    pub hidden_rest: bool,
    pub grace: Option<bool>,
    pub steal_previous: Option<f64>,
    pub slurs: Vec<(u8, &'static str, i8)>,
    pub tuplet: Option<(u32, u32)>,
    pub tuplet_start: Vec<crate::tuplets::Bracket>,
    pub tuplet_stop: Vec<crate::tuplets::Bracket>,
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
            rest_position: None,
            duration,
            written,
            heads: Vec::new(),
            measure_rest,
            hidden_rest: false,
            grace: None,
            steal_previous: None,
            slurs: Vec::new(),
            tuplet: None,
            tuplet_start: Vec::new(),
            tuplet_stop: Vec::new(),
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
    pub after_graces: BTreeMap<Tick, Vec<(Tick, Tick, Note)>>,
    pub graces: BTreeMap<Tick, Vec<(Tick, Note)>>,
    pub staff_changes: BTreeMap<(Tick, Tick), usize>,
}

impl Voice {
    // Attach after splitting so the mark follows the final tied fragment.
    pub(super) fn attach_breaths(&mut self, events: &[&Event], warnings: &mut crate::Warnings<'_>) {
        for event in events.iter().filter(|e| e.kind == "breath") {
            let previous = self.notes.range_mut(..event.time).next_back();
            if let Some((_, note)) = previous
                .filter(|(start, note)| event.grace == 0 && event.time - **start == note.duration)
            {
                note.articulations
                    .push(Mark::Articulation("breath-mark", 0));
            } else {
                warnings.omit(event, "a breath without a preceding note");
            }
        }
    }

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

    let has_written = events
        .iter()
        .any(|e| matches!(e.kind.as_str(), "note" | "rest" | "measure-rest"));
    let mut written_times = Vec::new();
    let mut tuplet_ranges = Vec::new();
    if has_written {
        for &event in events {
            match event.kind.as_str() {
                "note" | "rest" | "measure-rest" if event.grace == 0 => {
                    written_times.push(event.time);
                }
                "tuplet" => {
                    if let Ok(RawTuplet(_, _, length, _)) = event.fields::<RawTuplet>() {
                        if let Ok(len) = ticks(length, scale) {
                            if let Some(end) = event.time.checked_add(len).filter(|_| len > 0) {
                                tuplet_ranges.push((event.time, end));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        written_times.sort_unstable();
        written_times.dedup();
    }

    let mut voice = Voice::default();
    let mut slurs = Slurs::new(source, recover);
    let mut pending_ties = Vec::new();
    for ((time, grace), frame) in frames {
        let mut positions = positions(&frame, source)?;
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
                        style,
                    ) = event.fields()?;
                    let key = (sound, &event.position);
                    let (tie_start, tie_stop) = ties.remove(&key).unwrap_or_default();
                    let lines = glisses.remove(&key).unwrap_or_default();
                    let sound = match (key.0, style) {
                        (RawSound::Drum(name), Some(style)) => {
                            style.resolve(name, event, source)?
                        }
                        (raw, None) => raw.resolve(event, source)?,
                        _ => return Err(invalid_events()),
                    };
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
                                add_articulation(
                                    &mut head.articulations,
                                    &art.2,
                                    art.4,
                                    event,
                                    warnings,
                                );
                            }
                            "laissez-vibrer-event" => head.articulations.push(Mark::LetRing),
                            "repeat-tie-event" => head.articulations.push(Mark::RepeatTie),
                            "fingering-event" => head.articulations.push(Mark::finger(&art.2)?),
                            "slur-event" | "phrasing-slur-event" => {
                                slurs.apply(note, event, &art.0, art.1, art.3, art.4)?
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
                _ => {}
            }
        }
        // MusicXML needs a note or rest to carry a grace group, and <forward>
        // carries no <time-modification>, so scaled/tuplet skips must also
        // materialize as hidden rests instead of breaking surrounding tuplets.
        if grace == 0 && note.is_none() {
            let needs_grace_carrier = voice.graces.contains_key(&time);
            let inside_tuplet = tuplet_ranges
                .iter()
                .any(|&(start, end)| start <= time && time < end);
            if needs_grace_carrier || has_written {
                let mut skips = frame.iter().copied().filter(|e| e.kind == "skip");
                if needs_grace_carrier {
                    for skip in skips {
                        let (written,): (Duration,) = skip.fields()?;
                        if written.0 .0 <= 0 {
                            continue;
                        }
                        if note.is_some() {
                            return Err(skip.fail(source, "ambiguous skips after grace notes"));
                        }
                        let mut rest = Note::new(ticks(written.0, scale)?, written, false);
                        rest.hidden_rest = true;
                        note = Some(rest);
                        representative = Some(skip);
                    }
                } else if let (Some(skip), None) = (skips.next(), skips.next()) {
                    let (written,): (Duration,) = skip.fields()?;
                    let non_dyadic = !crate::measures::is_dyadic(written.0 .0, written.0 .1);
                    if written.0 .0 > 0
                        && (inside_tuplet || non_dyadic)
                        && (-3..=10).contains(&written.1)
                        && written.2 <= 8
                    {
                        let dur = ticks(written.0, scale)?;
                        let prev_ok = voice.notes.last_key_value().is_none_or(|(start, prev)| {
                            start.saturating_add(prev.duration) <= time
                        });
                        let next_ok = written_times
                            .get(written_times.partition_point(|&t| t <= time))
                            .is_none_or(|&next| time.saturating_add(dur) <= next);
                        if prev_ok && next_ok {
                            let mut rest = Note::new(dur, written, false);
                            rest.hidden_rest = true;
                            note = Some(rest);
                            representative = Some(skip);
                        }
                    }
                }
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
                    .position(|(sound, t, g)| {
                        // A metered release shares the next grace group's main
                        // moment. Only its first frame can consume this tie.
                        sound == &head.sound
                            && *t == time
                            && (*g == grace || (*g == 0 && grace < 0))
                    })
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
            for annotation in &frame {
                match annotation.kind.as_str() {
                    "slur-event" | "phrasing-slur-event" => {
                        let RawSlur(direction, id, placement) = annotation.fields()?;
                        slurs.apply(
                            note,
                            annotation,
                            &annotation.kind,
                            direction,
                            id,
                            placement,
                        )?;
                    }
                    "articulation-event" => {
                        let RawArticulation(name, placement) = annotation.fields()?;
                        add_articulation(
                            &mut note.articulations,
                            &name,
                            placement,
                            annotation,
                            warnings,
                        );
                    }
                    "fingering-event" => {
                        let (digit,): (u8,) = annotation.fields()?;
                        note.articulations.push(Mark::Finger(digit));
                    }
                    "laissez-vibrer-event" | "repeat-tie-event" => {
                        let mark = if annotation.kind == "laissez-vibrer-event" {
                            Mark::LetRing
                        } else {
                            Mark::RepeatTie
                        };
                        for head in &mut note.heads {
                            head.articulations.push(mark);
                        }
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
                        if !note.heads.is_empty() {
                            note.stem = Some(direction);
                        }
                    }
                    "rest-position" => {
                        let (position,): (i8,) = annotation.fields()?;
                        if note.heads.is_empty() && !note.measure_rest {
                            note.rest_position = Some(position);
                        }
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
            voice.notes.insert(time, note);
        }
    }
    crate::tuplets::attach(&mut voice, events, scale, source)?;
    if !pending_ties.is_empty() {
        return Err(super::unsupported(source, &[], "a non-adjacent tie"));
    }
    slurs.finish(&mut voice, warnings)?;
    crate::graces::attach(&mut voice, events, source, warnings)?;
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
