use std::str::FromStr;

use crate::{
    chord::Chord,
    chord::root::{pitch_class, step_num},
    defaults::{FloatType, IntegerType},
    duration::{Duration, DurationType},
    error::{Error, Result},
    interval::Interval,
    pitch::Pitch,
};
use std::collections::BTreeSet;

mod figure;
mod parse;
mod realize;
mod tables;

pub(crate) use figure::{chord_symbol_spellings, chord_symbol_spellings_with_root};
pub(crate) use tables::{
    CHORD_KIND_ALIASES, Music21ChordType, current_abbreviation_for_kind, notation_for_kind,
};

use parse::*;
pub(crate) use realize::{ChordStepModification, ChordStepModificationType};
use tables::*;

/// Tertian quality parsed from a chord symbol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ChordQuality {
    /// Major triad or major-family sonority.
    Major,
    /// Minor triad or minor-family sonority.
    Minor,
    /// Dominant seventh-family sonority.
    Dominant,
    /// Diminished triad or diminished-family sonority.
    Diminished,
    /// Augmented triad sonority.
    Augmented,
    /// Half-diminished seventh-family sonority.
    HalfDiminished,
    /// Suspended-second sonority.
    Suspended2,
    /// Suspended-fourth sonority.
    Suspended4,
    /// Power-chord sonority containing a root and fifth.
    Power,
    /// A single pitch: music21's `pedal` kind.
    Pedal,
}

/// A chord-symbol alteration such as `b5` or `#11`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChordAlteration {
    degree: u8,
    semitones: IntegerType,
}

impl ChordAlteration {
    /// Creates an alteration for a scale degree and semitone displacement.
    pub fn new(degree: u8, semitones: IntegerType) -> Self {
        Self { degree, semitones }
    }

    /// Returns the altered or added chord degree.
    pub fn degree(&self) -> u8 {
        self.degree
    }

    /// Returns the semitone displacement from the unaltered degree.
    pub fn semitones(&self) -> IntegerType {
        self.semitones
    }
}

/// Parsed chord symbol.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
pub struct ChordSymbol {
    figure: String,
    root: Pitch,
    bass: Option<Pitch>,
    quality: ChordQuality,
    extensions: Vec<u8>,
    alterations: Vec<ChordAlteration>,
    #[cfg_attr(feature = "serde", serde(default))]
    omissions: Vec<u8>,
    #[cfg_attr(feature = "serde", serde(default))]
    additions: Vec<ChordAlteration>,
    /// music21's kind, where the shorthand is one of its abbreviations.
    #[cfg_attr(feature = "serde", serde(default))]
    kind: Option<String>,
    /// What music21 reads after the kind, applied in order when the symbol
    /// is realized.
    #[cfg_attr(feature = "serde", serde(default))]
    modifications: Vec<ChordStepModification>,
    /// How long the symbol holds. A symbol as written takes no time, as
    /// music21's takes none.
    #[cfg_attr(feature = "serde", serde(default = "no_time"))]
    duration: Duration,
    /// How the kind is written where a score says, as `M` for a major
    /// triad: music21's `chordKindStr`.
    #[cfg_attr(feature = "serde", serde(default))]
    kind_text: crate::display::Drawn<Option<String>>,
    #[cfg_attr(feature = "serde", serde(default))]
    placement: crate::display::Drawn<Option<crate::notation::Placement>>,
    /// Syllables sung to the symbol, which music21 lets any note-like
    /// object carry.
    #[cfg_attr(feature = "serde", serde(default))]
    lyrics: Vec<crate::notation::Lyric>,
    /// The pitches a transposition left, each moved on its own as music21
    /// moves a chord's, which stand in for the ones the figure would sound.
    #[cfg_attr(feature = "serde", serde(default))]
    transposed: Option<Vec<Pitch>>,
    frame: Option<String>,
    /// The Roman numeral the symbol was read off, where it is written as
    /// one: MusicXML 4's `<numeral>` in place of a root.
    #[cfg_attr(feature = "serde", serde(default))]
    numeral: Option<Box<NumeralFigure>>,
}

/// Whether a numeral written as a harmony shows its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum KeyDisplay {
    /// The key is the one in force: music21's `followsKeyChange` false.
    Hidden,
    /// The numeral is the first in a new key, which is shown.
    Shown,
}

/// What MusicXML 4 writes of a Roman numeral as a `<numeral>`: music21's
/// `romanNumeralToXml` with `writeAsChord` off.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NumeralFigure {
    /// The figure without what follows a slash: music21's `primaryFigure`.
    pub figure: String,
    /// The scale degree of the root, one to seven.
    pub degree: u8,
    /// The alteration written in front of the numeral, in semitones.
    pub front_alteration: Option<FloatType>,
    /// The key's count of sharps, flats negative.
    pub fifths: IntegerType,
    /// The mode MusicXML names: `major`, `minor`, or for the sixth and
    /// seventh degrees of a minor key the form of minor they come from.
    pub mode: String,
    /// Whether the key is shown.
    pub key: KeyDisplay,
}

impl NumeralFigure {}

/// The length of a symbol nobody has given one: none at all.
fn no_time() -> Duration {
    Duration::from_type(DurationType::Zero)
}

/// The kind a shorthand names outright, music21's `_getKindFromShortHand`:
/// the shorthand up to its first `add`, `alter`, `omit` or `subtract`, and
/// up to the first sharp or flat that has a digit after it, matched whole
/// against the abbreviations. With it, how much of the shorthand it took.
fn music21_kind(shorthand: &str) -> Option<(&'static Music21ChordType, usize)> {
    let mut cut = shorthand.len();
    for marker in ["add", "alter", "omit", "subtract"] {
        if let Some(at) = shorthand.find(marker) {
            cut = cut.min(at);
        }
    }
    let mut head = &shorthand[..cut];
    if let Some(at) = head.find('#')
        && head[at + 1..].starts_with(|c: char| c.is_ascii_digit())
    {
        head = &head[..at];
    }
    if let Some(at) = head.find('b')
        && at < head.len() - 1
        && head[at + 1..].starts_with(|c: char| c.is_ascii_digit())
        && !head.contains("ob9")
        && !head.contains("øb9")
    {
        head = &head[..at];
    }
    MUSIC21_CHORD_TYPES
        .iter()
        .find(|chord_type| chord_type.abbreviations.contains(&head))
        .map(|chord_type| (chord_type, head.len()))
}

/// What music21's `_parseFigure` reads out of the shorthand after the kind:
/// the `add`, `alter`, `omit` and `subtract` tokens in the order written,
/// then every sharpened or flattened degree left over, each as an addition.
/// `None` where the leftover is not degrees at all, which music21 refuses.
/// What Python's `int` makes of a string of digits: an optional sign and
/// at least one digit, and nothing for anything else.
fn python_int(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn music21_modifications(remaining: &str) -> Option<Vec<ChordStepModification>> {
    const MARKERS: [(&str, ChordStepModificationType); 4] = [
        ("add", ChordStepModificationType::Add),
        ("alter", ChordStepModificationType::Alter),
        ("omit", ChordStepModificationType::Subtract),
        ("subtract", ChordStepModificationType::Subtract),
    ];
    let mut out = Vec::new();
    let first_marker = MARKERS
        .iter()
        .filter_map(|(marker, _)| remaining.find(marker))
        .min();
    if let Some(start) = first_marker {
        let mut text = &remaining[start..];
        while let Some((at, marker, kind)) = MARKERS
            .iter()
            .filter_map(|(marker, kind)| text.find(marker).map(|at| (at, *marker, *kind)))
            .min_by_key(|(at, _, _)| *at)
        {
            let mut rest = &text[at + marker.len()..];
            let mut alter = 0;
            while let Some(sign) = rest.chars().next().filter(|c| matches!(c, 'b' | '-' | '#')) {
                alter += if sign == '#' { 1 } else { -1 };
                rest = &rest[1..];
            }
            let digits = rest.chars().take_while(char::is_ascii_digit).count().min(2);
            let degree_text = &rest[..digits];
            if let Ok(degree) = degree_text.parse::<u8>() {
                out.push(ChordStepModification::new(kind, degree, alter).ok()?);
            }
            text = &rest[digits..];
        }
    }

    // The degrees before any marker, sharpened or flattened, each an
    // addition: `b9` in `C7b9`, or `#5b9` in `C7#5b9`.
    let before: String = remaining[..first_marker.unwrap_or(remaining.len())].replace(',', "");
    let mut items: Vec<String> = Vec::new();
    if before.contains(['b', '#']) {
        let chars: Vec<char> = before.chars().collect();
        let mut current = String::new();
        let mut index = 0;
        while index < chars.len() {
            if matches!(chars[index], 'b' | '#') {
                if !current.is_empty() {
                    items.push(std::mem::take(&mut current));
                }
                let mut group = String::new();
                while index < chars.len() && matches!(chars[index], 'b' | '#') {
                    group.push(chars[index]);
                    index += 1;
                }
                while index < chars.len() && !matches!(chars[index], 'b' | '#') {
                    group.push(chars[index]);
                    index += 1;
                }
                items.push(group);
            } else {
                current.push(chars[index]);
                index += 1;
            }
        }
        if !current.is_empty() {
            items.push(current);
        }
    } else if !before.is_empty() {
        items.push(before);
    }

    // What is left is degrees and nothing else: music21 hands each to
    // Python's `int` once its sharps and flats are off, and refuses anything
    // `int` refuses. `int` takes a sign, so `b-7` is a flat seventh.
    let mut tokens: Vec<String> = Vec::new();
    for item in items {
        let unsigned: String = item.chars().filter(|c| !matches!(c, 'b' | '#')).collect();
        let number = python_int(&unsigned)?;
        if number > 20 {
            // Several degrees run together, `69` or `b913`: a `1` takes the
            // digit after it, and an accidental waits for the digit after it.
            let chars: Vec<char> = item.chars().collect();
            let mut prefix = String::new();
            let mut skip = false;
            for (index, &ch) in chars.iter().enumerate() {
                if skip {
                    skip = false;
                    continue;
                }
                if ch == '1' {
                    let mut token = String::from(ch);
                    if let Some(next) = chars.get(index + 1) {
                        token.push(*next);
                    }
                    tokens.push(token);
                    skip = true;
                } else if matches!(ch, 'b' | '#') {
                    prefix.push(ch);
                } else {
                    prefix.push(ch);
                    tokens.push(std::mem::take(&mut prefix));
                }
            }
        } else {
            tokens.push(item);
        }
    }
    for token in tokens {
        let alter = if token.contains('b') {
            -(token.matches('b').count() as IntegerType)
        } else {
            token.matches('#').count() as IntegerType
        };
        // music21's `[1-9]+`: the first run of digits without a nought, so
        // `10` is a one.
        let nonzero = |c: &char| matches!(c, '1'..='9');
        let digits: String = token
            .chars()
            .skip_while(|c| !nonzero(c))
            .take_while(nonzero)
            .collect();
        if let Ok(degree) = digits.parse::<u8>() {
            out.push(
                ChordStepModification::new(ChordStepModificationType::Add, degree, alter).ok()?,
            );
        }
    }
    Some(out)
}

impl ChordSymbol {
    /// Parses a chord symbol such as `"Cmaj7"`, `"F#m7b5"`, or `"Bb7#11"`.
    ///
    /// A `b` after the root's letter is read as a flat, as a lead sheet
    /// writes one; [`Self::parse_music21`] reads a figure as music21 does.
    pub fn parse(figure: impl Into<String>) -> Result<Self> {
        Self::parse_with(figure.into(), false)
    }

    /// Parses a figure exactly as music21's `ChordSymbol` reads one, where
    /// a root or a bass is a letter with only `#` and `-` after it. A `b`
    /// is not a flat there: `Bb7` is a B major triad with a flattened
    /// seventh added, and `Ebmaj7` is no figure at all, since `bmaj7` names
    /// no kind.
    ///
    /// The root is the letter at the front, or everything before a comma;
    /// the bass is a `/` and a letter wherever it stands, so `C/B- add 2`
    /// adds a second to a C triad over B flat; and what is left names one
    /// of music21's kinds and its modifications, or is a list of degrees
    /// over no kind at all — `C35b7` is a root with a third, a fifth and a
    /// flat seventh added to it. Anything else is refused with music21's
    /// words.
    pub fn parse_music21(figure: impl Into<String>) -> Result<Self> {
        let figure = figure.into();
        let compact: String = figure.chars().filter(|c| !c.is_whitespace()).collect();
        let refused_root = || {
            Error::Chord(format!(
                "Chord {compact} does not begin with a valid root note."
            ))
        };
        let (root_text, rest) = match compact.find(',') {
            Some(at) => {
                let root = compact[..at].to_string();
                let rest = compact.replace(',', "").replace(root.as_str(), "");
                (root, rest)
            }
            None => {
                let mut letters = compact.char_indices();
                match letters.next() {
                    Some((_, first)) if "ABCDEFGabcdefg".contains(first) => {}
                    _ => return Err(refused_root()),
                }
                let end = letters
                    .find(|(_, c)| !matches!(c, '#' | '-'))
                    .map_or(compact.len(), |(at, _)| at);
                let root = compact[..end].to_string();
                let rest = compact.replacen(root.as_str(), "", 1);
                (root, rest)
            }
        };
        // A root the pattern reads but no pitch spells, `C#-`, is refused by
        // the pitch, as music21 lets its accidental error through.
        let root = Pitch::from_name(&root_text)?;
        // The bass is `/` and a root-shaped name wherever it stands, and it
        // is taken out of what is left wherever it appears there.
        let mut bass = None;
        let mut remaining = rest.clone();
        if let Some(slash) = compact.find('/') {
            let after = &compact[slash + 1..];
            let mut letters = after.char_indices();
            if let Some((_, first)) = letters.next()
                && "ABCDEFGabcdefg".contains(first)
            {
                let end = letters
                    .find(|(_, c)| !matches!(c, '#' | '-'))
                    .map_or(after.len(), |(at, _)| at);
                let written = &after[..end];
                bass = Some(Pitch::from_name(written)?);
                remaining = rest.replace(&format!("/{written}"), "");
            }
        }
        let (kind, taken) = match music21_kind(&remaining) {
            Some((chord_type, taken)) => (chord_type.kind.to_string(), taken),
            None => (String::new(), 0),
        };
        let refused = || {
            let mut said = remaining[taken..].replace(',', "");
            for marker in ["add", "alter", "omit", "subtract"] {
                if let Some(at) = said.find(marker) {
                    said.truncate(at);
                }
            }
            Error::Chord(format!(
                "Invalid chord abbreviation '{said}'; see music21.harmony.CHORD_TYPES for valid abbreviations or specify all alterations."
            ))
        };
        let modifications = music21_modifications(&remaining[taken..]).ok_or_else(refused)?;
        // The crate's own reading of the letters, which says nothing about
        // the root and so is read over C; music21 carries no such reading
        // and sounds only what the kind and its modifications say.
        let own = Self::parse_with(format!("C{remaining}"), false).ok();
        Ok(Self {
            figure: figure.trim().to_string(),
            root,
            bass,
            quality: own.as_ref().map_or(ChordQuality::Major, |own| own.quality),
            extensions: own
                .as_ref()
                .map(|own| own.extensions.clone())
                .unwrap_or_default(),
            alterations: own.map(|own| own.alterations).unwrap_or_default(),
            omissions: Vec::new(),
            additions: Vec::new(),
            kind: Some(kind),
            modifications,
            duration: no_time(),
            kind_text: crate::display::Drawn(None),
            placement: crate::display::Drawn(None),
            lyrics: Vec::new(),
            transposed: None,
            frame: None,
            numeral: None,
        })
    }

    fn parse_with(figure: String, music21: bool) -> Result<Self> {
        let trimmed = figure.trim();
        if trimmed.is_empty() {
            return Err(Error::Chord("chord symbol cannot be empty".to_string()));
        }
        // music21 drops every space before reading a figure, so `C7 omit 3`
        // is `C7omit3`.
        let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();

        let (body, bass_segment) = match compact.split_once('/') {
            Some((body, bass)) => (body, Some(bass)),
            None => (compact.as_str(), None),
        };
        let body_parts = split_music21_pitch_modifiers(body);
        let bass_parts = bass_segment.map(split_music21_pitch_modifiers);
        let bass = bass_parts
            .as_ref()
            .map(|parts| parse_pitch_only(&parts.base, music21))
            .transpose()?;

        let (root_name, suffix) = parse_pitch_prefix(&body_parts.base, music21)?;
        let root = Pitch::from_name(root_name)?;
        let suffix_without_additions = strip_addition_groups(suffix);
        let mut additions = parse_additions(suffix);
        let mut omissions = parse_omissions(suffix);
        for pitch_name in body_parts
            .additions
            .iter()
            .chain(bass_parts.iter().flat_map(|parts| parts.additions.iter()))
        {
            if let Some(addition) = pitch_name_addition(&root, pitch_name) {
                additions.push(addition);
            }
        }
        for pitch_name in body_parts
            .omissions
            .iter()
            .chain(bass_parts.iter().flat_map(|parts| parts.omissions.iter()))
        {
            if let Some(omission) = pitch_name_degree(&root, pitch_name)
                && !omissions.contains(&omission)
            {
                omissions.push(omission);
            }
        }

        let mut alterations = parse_alterations(&suffix_without_additions);
        add_implicit_music21_alterations(&suffix_without_additions, &mut alterations);
        let extensions = parse_extensions(&suffix_without_additions, &alterations);
        let quality = parse_quality(&suffix_without_additions, &alterations);
        // music21's `_getKindFromShortHand` names the kind outright, and
        // what it leaves is read as music21 reads it; a leftover that is not
        // degrees is a figure music21 refuses, which the crate then reads
        // its own way.
        // The whole of the figure after the root, `add` and `omit` included,
        // which the pitch-modifier split above took off `suffix`.
        let full_suffix = &body[body_parts.base.len() - suffix.len()..];
        let (kind, modifications) = match music21_kind(full_suffix) {
            Some((chord_type, taken)) => match music21_modifications(&full_suffix[taken..]) {
                Some(modifications) => (Some(chord_type.kind.to_string()), modifications),
                None => (None, Vec::new()),
            },
            None => (None, Vec::new()),
        };

        Ok(Self {
            figure: trimmed.to_string(),
            root,
            bass,
            quality,
            extensions,
            alterations,
            omissions,
            additions,
            kind,
            modifications,
            duration: no_time(),
            kind_text: crate::display::Drawn(None),
            placement: crate::display::Drawn(None),
            lyrics: Vec::new(),
            transposed: None,
            frame: None,
            numeral: None,
        })
    }

    /// A symbol saying nothing sounds, written `N.C.` unless `text` says
    /// otherwise: music21's `NoChord`, whose kind is `none`. It has a root
    /// only because every symbol has one; it sounds no pitches at all.
    pub fn no_chord(text: Option<String>) -> Self {
        Self {
            figure: "N.C.".to_string(),
            root: Pitch::from_name("C").expect("C is a pitch name"),
            bass: None,
            quality: ChordQuality::Major,
            extensions: Vec::new(),
            alterations: Vec::new(),
            omissions: Vec::new(),
            additions: Vec::new(),
            kind: Some("none".to_string()),
            modifications: Vec::new(),
            duration: no_time(),
            kind_text: crate::display::Drawn(Some(text.unwrap_or_else(|| "N.C.".to_string()))),
            placement: crate::display::Drawn(None),
            lyrics: Vec::new(),
            transposed: None,
            frame: None,
            numeral: None,
        }
    }

    pub(crate) fn frame(&self) -> Option<&str> {
        self.frame.as_deref()
    }

    pub(crate) fn set_frame(&mut self, frame: String) {
        self.frame = Some(frame);
    }

    /// The syllables sung to the symbol, one per verse.
    pub fn lyrics(&self) -> &[crate::notation::Lyric] {
        &self.lyrics
    }

    /// The same, for editing in place.
    pub fn lyrics_mut(&mut self) -> &mut Vec<crate::notation::Lyric> {
        &mut self.lyrics
    }

    /// Adds a syllable as a verse, as [`crate::note::Note::add_lyric`] does:
    /// music21's `addLyric`.
    pub fn add_lyric(&mut self, text: &str, number: Option<IntegerType>, apply_raw: bool) {
        crate::notation::verses::add(&mut self.lyrics, text, number, apply_raw);
    }

    /// Whether this says nothing sounds: music21's `NoChord`.
    pub fn is_no_chord(&self) -> bool {
        self.kind.as_deref() == Some("none")
    }

    /// How the kind is written where a score says, as `M` for a major
    /// triad: music21's `chordKindStr`.
    pub fn kind_text(&self) -> Option<&str> {
        self.kind_text.0.as_deref()
    }

    /// Says how the kind is written.
    pub fn set_kind_text(&mut self, text: Option<String>) {
        self.kind_text.0 = text.filter(|text| !text.is_empty());
    }

    /// Which side of the staff the symbol is written on, where a score says.
    pub fn placement(&self) -> Option<crate::notation::Placement> {
        self.placement.0
    }

    /// Says which side of the staff the symbol is written on.
    pub fn set_placement(&mut self, placement: Option<crate::notation::Placement>) {
        self.placement.0 = placement;
    }

    /// How long the symbol holds. A symbol as written takes no time, which
    /// is music21's default; [`realize_chord_symbol_durations`] gives each
    /// one in a stream the time until the next.
    pub fn duration(&self) -> &Duration {
        &self.duration
    }

    /// Says how long the symbol holds.
    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = duration;
    }

    /// The same symbol holding for a given time.
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// The Roman numeral the symbol is written as, where it is one.
    pub fn numeral(&self) -> Option<&NumeralFigure> {
        self.numeral.as_deref()
    }

    /// music21's `chordKind`: the kind the shorthand names, where it is one
    /// of music21's abbreviations, so `Cmaj7` is `major-seventh` and `CN6`
    /// the Neapolitan. `None` for a shorthand the crate reads on its own.
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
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

    /// Returns the parsed chord quality.
    pub fn quality(&self) -> ChordQuality {
        self.quality
    }

    /// Returns parsed extension degrees.
    pub fn extensions(&self) -> &[u8] {
        &self.extensions
    }

    /// Returns parsed alterations.
    pub fn alterations(&self) -> &[ChordAlteration] {
        &self.alterations
    }

    /// Returns degrees omitted with `no...` or `omit...` markers.
    pub fn omissions(&self) -> &[u8] {
        &self.omissions
    }

    /// Returns parsed added tones from `add(...)` groups.
    pub fn additions(&self) -> &[ChordAlteration] {
        &self.additions
    }

    /// Rebuilds the figure from the parsed parts in one canonical spelling:
    /// music21's `findFigure`. Whatever was typed, a half-diminished seventh
    /// comes back as `m7b5`, an augmented triad as `aug`, an added ninth as
    /// `add(9)`, and the result parses back to the same chord.
    pub fn find_figure(&self) -> String {
        let mut figure = self.root.name();
        figure.push_str(&self.quality_and_extension());
        for alteration in &self.alterations {
            if alteration.degree == 5 && self.fifth_is_implied() {
                continue;
            }
            figure.push_str(&alteration_text(alteration));
        }
        for addition in &self.additions {
            figure.push_str(&format!("add({})", alteration_text(addition)));
        }
        for omission in &self.omissions {
            figure.push_str(&format!("no{omission}"));
        }
        if let Some(bass) = &self.bass
            && bass.name() != self.root.name()
        {
            figure.push('/');
            figure.push_str(&bass.name());
        }
        figure
    }

    /// The same chord on a transposed root and bass, its figure rebuilt by
    /// [`Self::find_figure`]: music21's `transpose`, so `B-/D` up a major
    /// second is `C/E`.
    pub fn transpose(&self, interval: &Interval) -> Result<ChordSymbol> {
        let mut transposed = self.clone();
        // music21 moves a chord's pitches one by one; a symbol sounding
        // nothing it leaves be.
        if !self.is_no_chord() {
            let moved = self
                .pitches()?
                .iter()
                .map(|pitch| interval.transpose_pitch(pitch))
                .collect::<Result<Vec<_>>>()?;
            transposed.transposed = Some(moved);
        }
        transposed.root = self.root.transpose(interval)?;
        transposed.bass = self
            .bass
            .as_ref()
            .map(|bass| bass.transpose(interval))
            .transpose()?;
        transposed.figure = transposed.find_figure();
        Ok(transposed)
    }

    /// Whether the chord can stand in the given inversion: music21's
    /// `inversionIsValid`, which reads the kind — first and second
    /// inversions for anything but a pedal, a third for the sevenths and
    /// the stacked kinds above them, a fourth for the ninths and up, a fifth
    /// for the elevenths and thirteenths. A shorthand naming no kind of
    /// music21's is read by the extensions the crate found in it. Root
    /// position is not an inversion.
    pub fn inversion_is_valid(&self, inversion: u8) -> bool {
        if let Some(kind) = &self.kind {
            return realize::inversion_is_valid_for_kind(kind, inversion);
        }
        let highest = self
            .extensions
            .iter()
            .copied()
            .filter(|degree| matches!(degree, 7 | 9 | 11 | 13))
            .max()
            .unwrap_or(5);
        match inversion {
            1 | 2 => true,
            3 => highest >= 7,
            4 => highest >= 9,
            5 => highest >= 11,
            _ => false,
        }
    }

    /// The degrees added to, taken from or altered in the kind: music21's
    /// `chordStepModifications`, read off the figure or handed over.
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
        self.transposed = None;
    }

    /// Replaces every chord-step modification at once.
    pub fn set_chord_step_modifications(&mut self, modifications: Vec<ChordStepModification>) {
        self.modifications = modifications;
        self.transposed = None;
    }

    /// A symbol given as MusicXML gives one: a root, one of music21's chord
    /// kinds, and a bass where it is not the root, rather than a figure.
    /// The figure is written as music21 would write that kind.
    pub fn from_kind(root: Pitch, kind: &str, bass: Option<Pitch>) -> Result<Self> {
        let abbreviation = current_abbreviation_for_kind(kind)
            .ok_or_else(|| Error::Chord(format!("no such chord kind: {kind}")))?;
        let mut figure = format!("{}{abbreviation}", root.name());
        if let Some(bass) = bass.as_ref().filter(|bass| bass.name() != root.name()) {
            figure.push('/');
            figure.push_str(&bass.name());
        }
        let mut symbol = Self::parse(&figure)?;
        symbol.kind = Some(kind.to_string());
        symbol.modifications.clear();
        symbol.root = root;
        if bass.is_some() {
            symbol.bass = bass;
        }
        Ok(symbol)
    }

    /// The same symbol as a chord of another kind, with no modifications:
    /// a kind music21's table has been given while a program runs, which
    /// the crate's own table has not got.
    pub fn with_kind(mut self, kind: &str) -> Self {
        self.kind = Some(kind.to_string());
        self.modifications.clear();
        self.transposed = None;
        self
    }

    /// Sets the root the symbol is sounded on.
    pub fn set_root(&mut self, root: Pitch) {
        self.root = root;
        self.transposed = None;
    }

    /// Sets the bass, or takes it away with `None`.
    pub fn set_bass(&mut self, bass: Option<Pitch>) {
        self.bass = bass;
        self.transposed = None;
    }

    fn fifth_is_implied(&self) -> bool {
        matches!(
            self.quality,
            ChordQuality::Diminished | ChordQuality::Augmented | ChordQuality::HalfDiminished
        )
    }

    /// The quality with the extension it is written with: the highest
    /// extension that no alteration accounts for, so `E7#9` keeps its `7`.
    fn quality_and_extension(&self) -> String {
        let seventh_family = self
            .extensions
            .iter()
            .copied()
            .filter(|degree| matches!(degree, 7 | 9 | 11 | 13))
            .filter(|degree| {
                !self
                    .alterations
                    .iter()
                    .any(|alteration| alteration.degree == *degree)
            })
            .max()
            .or_else(|| {
                self.extensions
                    .iter()
                    .any(|degree| matches!(degree, 7 | 9 | 11 | 13))
                    .then_some(7)
            });
        let sixth = self.extensions.contains(&6);
        let extension = |written: &str| -> String {
            match seventh_family {
                Some(degree) => format!("{written}{degree}"),
                None if sixth => format!("{written}6"),
                None => written.to_string(),
            }
        };
        match self.quality {
            ChordQuality::Major => match seventh_family {
                Some(degree) => format!("maj{degree}"),
                None if sixth => "6".to_string(),
                None => String::new(),
            },
            ChordQuality::Minor => extension("m"),
            ChordQuality::Dominant => seventh_family.unwrap_or(7).to_string(),
            ChordQuality::Diminished => extension("dim"),
            ChordQuality::Augmented => extension("aug"),
            ChordQuality::HalfDiminished => format!("m{}b5", seventh_family.unwrap_or(7)),
            ChordQuality::Suspended2 => match seventh_family {
                Some(degree) => format!("{degree}sus2"),
                None => "sus2".to_string(),
            },
            ChordQuality::Suspended4 => match seventh_family {
                Some(degree) => format!("{degree}sus4"),
                None => "sus4".to_string(),
            },
            ChordQuality::Power => "5".to_string(),
            ChordQuality::Pedal => "pedal".to_string(),
        }
    }

    /// Realizes the symbol as a chord: [`Self::pitches`], sounding
    /// together.
    pub fn to_chord(&self) -> Result<Chord> {
        Chord::new(self.pitches()?.as_slice())
    }

    /// The pitches a transposition left the symbol sounding, each moved on
    /// its own, where it has been transposed; [`ChordSymbol::pitches`]
    /// answers them.
    pub fn transposed_pitches(&self) -> Option<&[Pitch]> {
        self.transposed.as_deref()
    }

    /// The pitches the symbol sounds, with their octaves, lowest first:
    /// music21's `ChordSymbol._updatePitches`.
    ///
    /// The root is taken from octave three and the kind laid out above it; a
    /// ninth, eleventh or thirteenth has its upper notes lifted an octave; a
    /// bass the kind can invert onto is put under the chord by raising the
    /// notes below it, and one it cannot is added an octave under the root;
    /// the chord-step modifications are applied; and the whole is moved down
    /// until nothing is above the D over middle C, or up until nothing is
    /// below the piano's lowest A. So `C/E` is `E3 G3 C4`, `C11` is `C2 E2 G2
    /// Bb2 D3 F3`, and `Gm/F#` is `F#2 G3 Bb3 D4`.
    ///
    /// A shorthand naming none of music21's kinds is laid out the same way
    /// from the crate's own reading of it.
    pub fn pitches(&self) -> Result<Vec<Pitch>> {
        if self.is_no_chord() {
            return Ok(Vec::new());
        }
        if let Some(moved) = &self.transposed {
            return Ok(moved.clone());
        }
        // A kind music21's table has no notation for -- one a MusicXML file
        // names, as `minor-major` -- sounds as the empty kind does: the root,
        // and the bass where it is another note.
        if self.kind.as_deref() == Some("")
            || (self.kind.is_some() && self.kind_notation().is_none())
        {
            return realize::sound_chord_kind(
                &self.root,
                self.kind.as_deref().unwrap_or(""),
                self.bass.as_ref(),
                &self.modifications,
            );
        }
        match self.kind_notation() {
            Some(notation) => {
                let mut realized = realize::realize(
                    &self.root,
                    self.bass.as_ref(),
                    self.kind.as_deref(),
                    Some(notation),
                    None,
                    &self.modifications,
                )?;
                self.apply_own_reading(&mut realized.pitches, notation)?;
                Ok(realized.pitches)
            }
            None => {
                let mut intervals = self.spelled_intervals()?;
                intervals.sort_unstable_by_key(|(degree, _)| *degree);
                intervals.dedup();
                let names = intervals
                    .into_iter()
                    .map(|(_, name)| {
                        Ok(Interval::from_name(&name)?
                            .transpose_pitch(&self.root)?
                            .name())
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(
                    realize::realize(&self.root, self.bass.as_ref(), None, None, Some(names), &[])?
                        .pitches,
                )
            }
        }
    }

    /// What the crate reads beyond music21 over a kind: degrees omitted with
    /// `no`, and degrees added in `add(...)` groups or by naming a pitch,
    /// which its own figure writer produces.
    fn apply_own_reading(&self, pitches: &mut Vec<Pitch>, notation: &str) -> Result<()> {
        if !self.omissions.is_empty() {
            for (degree, name) in notation_intervals(notation)? {
                if !self.omissions.contains(&degree) {
                    continue;
                }
                let omitted = Interval::from_name(&name)?
                    .transpose_pitch(&self.root)?
                    .name();
                pitches.retain(|pitch| pitch.name() != omitted);
            }
        }
        for addition in &self.additions {
            let (_, name) = added_interval(addition)?;
            let pitch = Interval::from_name(name)?.transpose_pitch(&self.root)?;
            if pitches
                .iter()
                .any(|existing| existing.name() == pitch.name())
            {
                continue;
            }
            // Over the chord, where an added tone is written.
            let mut placed = pitch;
            let top = pitches.last().map_or(0.0, Pitch::ps);
            placed.set_octave(pitches.last().and_then(Pitch::octave));
            while placed.ps() <= top {
                let octave = placed.octave().unwrap_or(3);
                placed.set_octave(Some(octave + 1));
            }
            pitches.push(placed);
        }
        Ok(())
    }

    /// The notation the symbol is realized from when its shorthand names one
    /// of music21's kinds outright: `N6` is the Neapolitan whatever the
    /// crate's own reading of the letters would be.
    fn kind_notation(&self) -> Option<&'static str> {
        notation_for_kind(self.kind.as_deref()?)
    }

    /// The intervals the symbol's quality, extensions, alterations and
    /// additions spell, for a shorthand that names no kind outright.
    fn spelled_intervals(&self) -> Result<Vec<(u8, String)>> {
        let mut intervals = self.base_intervals();

        let highest = self
            .extensions
            .iter()
            .copied()
            .filter(|degree| !self.alterations.iter().any(|alt| alt.degree == *degree))
            .max()
            .unwrap_or(0);
        for extension in [6, 9, 11, 13] {
            let implied = match extension {
                9 => highest >= 11,
                11 => highest == 13,
                _ => false,
            };
            if (self.extensions.contains(&extension) || implied)
                && !self.alterations.iter().any(|alt| alt.degree == extension)
                && !self.omissions.contains(&extension)
            {
                intervals.push((extension, default_extension_interval(extension)));
            }
        }

        for alteration in &self.alterations {
            if alteration.degree == 5 {
                continue;
            }
            let altered = altered_interval(alteration)?;
            // An altered degree stands in place of the one the chord's own
            // quality would give, rather than sounding beside it: the seventh
            // of `F#mM7` is `E#` alone, not `E` and `E#` together.
            intervals.retain(|(degree, _)| *degree != altered.0);
            intervals.push(altered);
        }

        for addition in &self.additions {
            intervals.push(added_interval(addition)?);
        }

        Ok(intervals
            .into_iter()
            .map(|(degree, name)| (degree, name.to_string()))
            .collect())
    }

    fn base_intervals(&self) -> Vec<(u8, &'static str)> {
        let altered_fifth = self
            .alterations
            .iter()
            .find(|alteration| alteration.degree == 5)
            .and_then(|alteration| match alteration.semitones {
                -1 => Some("d5"),
                1 => Some("a5"),
                _ => None,
            });

        let fifth = altered_fifth.unwrap_or("P5");
        let has_seventh = self
            .extensions
            .iter()
            .any(|degree| matches!(degree, 7 | 9 | 11 | 13));

        let intervals = match self.quality {
            ChordQuality::Major => {
                if has_seventh {
                    vec![(1, "P1"), (3, "M3"), (5, fifth), (7, "M7")]
                } else {
                    vec![(1, "P1"), (3, "M3"), (5, fifth)]
                }
            }
            ChordQuality::Minor => {
                if has_seventh {
                    vec![(1, "P1"), (3, "m3"), (5, fifth), (7, "m7")]
                } else {
                    vec![(1, "P1"), (3, "m3"), (5, fifth)]
                }
            }
            ChordQuality::Dominant => vec![(1, "P1"), (3, "M3"), (5, fifth), (7, "m7")],
            ChordQuality::Diminished => {
                if has_seventh {
                    vec![(1, "P1"), (3, "m3"), (5, "d5"), (7, "d7")]
                } else {
                    vec![(1, "P1"), (3, "m3"), (5, "d5")]
                }
            }
            ChordQuality::Augmented => vec![(1, "P1"), (3, "M3"), (5, "a5")],
            ChordQuality::HalfDiminished => vec![(1, "P1"), (3, "m3"), (5, "d5"), (7, "m7")],
            ChordQuality::Suspended2 => vec![(1, "P1"), (2, "M2"), (5, fifth)],
            ChordQuality::Suspended4 => vec![(1, "P1"), (4, "P4"), (5, fifth)],
            ChordQuality::Power => vec![(1, "P1"), (5, fifth)],
            ChordQuality::Pedal => vec![(1, "P1")],
        };

        intervals
            .into_iter()
            .filter(|(degree, _)| !self.omissions.contains(degree))
            .collect()
    }
}

impl FromStr for ChordSymbol {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        Self::parse(value)
    }
}

impl TryFrom<&str> for ChordSymbol {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self> {
        Self::parse(value)
    }
}

impl TryFrom<String> for ChordSymbol {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        Self::parse(value)
    }
}
