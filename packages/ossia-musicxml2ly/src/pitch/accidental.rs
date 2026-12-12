use crate::defaults::{FloatType, IntegerType};
use crate::display::DisplayStyle;
use crate::error::{Error, Result};
use std::borrow::Cow;

use std::fmt::{Display, Formatter};
use std::hash::{Hash, Hasher};
use std::str::FromStr;

enum AccidentalEnum {
    Natural,
    HalfSharp,
    Sharp,
    OneAndAHalfSharp,
    DoubleSharp,
    TripleSharp,
    QuadrupleSharp,
    HalfFlat,
    Flat,
    OneAndAHalfFlat,
    DoubleFlat,
    TripleFlat,
    QuadrupleFlat,
}

impl AccidentalEnum {
    fn to_name(&self) -> &'static str {
        match self {
            AccidentalEnum::Natural => "natural",
            AccidentalEnum::HalfSharp => "half-sharp",
            AccidentalEnum::Sharp => "sharp",
            AccidentalEnum::OneAndAHalfSharp => "one-and-a-half-sharp",
            AccidentalEnum::DoubleSharp => "double-sharp",
            AccidentalEnum::TripleSharp => "triple-sharp",
            AccidentalEnum::QuadrupleSharp => "quadruple-sharp",
            AccidentalEnum::HalfFlat => "half-flat",
            AccidentalEnum::Flat => "flat",
            AccidentalEnum::OneAndAHalfFlat => "one-and-a-half-flat",
            AccidentalEnum::DoubleFlat => "double-flat",
            AccidentalEnum::TripleFlat => "triple-flat",
            AccidentalEnum::QuadrupleFlat => "quadruple-flat",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        match s {
            "natural" => Some(AccidentalEnum::Natural),
            "half-sharp" => Some(AccidentalEnum::HalfSharp),
            "sharp" => Some(AccidentalEnum::Sharp),
            "one-and-a-half-sharp" => Some(AccidentalEnum::OneAndAHalfSharp),
            "double-sharp" => Some(AccidentalEnum::DoubleSharp),
            "triple-sharp" => Some(AccidentalEnum::TripleSharp),
            "quadruple-sharp" => Some(AccidentalEnum::QuadrupleSharp),
            "half-flat" => Some(AccidentalEnum::HalfFlat),
            "flat" => Some(AccidentalEnum::Flat),
            "one-and-a-half-flat" => Some(AccidentalEnum::OneAndAHalfFlat),
            "double-flat" => Some(AccidentalEnum::DoubleFlat),
            "triple-flat" => Some(AccidentalEnum::TripleFlat),
            "quadruple-flat" => Some(AccidentalEnum::QuadrupleFlat),
            _ => None,
        }
    }

    fn to_alter(&self) -> FloatType {
        match self {
            AccidentalEnum::Natural => 0.0,
            AccidentalEnum::HalfSharp => 0.5,
            AccidentalEnum::Sharp => 1.0,
            AccidentalEnum::OneAndAHalfSharp => 1.5,
            AccidentalEnum::DoubleSharp => 2.0,
            AccidentalEnum::TripleSharp => 3.0,
            AccidentalEnum::QuadrupleSharp => 4.0,
            AccidentalEnum::HalfFlat => -0.5,
            AccidentalEnum::Flat => -1.0,
            AccidentalEnum::OneAndAHalfFlat => -1.5,
            AccidentalEnum::DoubleFlat => -2.0,
            AccidentalEnum::TripleFlat => -3.0,
            AccidentalEnum::QuadrupleFlat => -4.0,
        }
    }

    fn from_alter_str(s: &str) -> Option<Self> {
        match s {
            "-4.0" => Some(AccidentalEnum::QuadrupleFlat),
            "-3.0" => Some(AccidentalEnum::TripleFlat),
            "-2.0" => Some(AccidentalEnum::DoubleFlat),
            "-1.5" => Some(AccidentalEnum::OneAndAHalfFlat),
            "-1.0" => Some(AccidentalEnum::Flat),
            "-0.5" => Some(AccidentalEnum::HalfFlat),
            "0.0" => Some(AccidentalEnum::Natural),
            "0.5" => Some(AccidentalEnum::HalfSharp),
            "1.0" => Some(AccidentalEnum::Sharp),
            "1.5" => Some(AccidentalEnum::OneAndAHalfSharp),
            "2.0" => Some(AccidentalEnum::DoubleSharp),
            "3.0" => Some(AccidentalEnum::TripleSharp),
            "4.0" => Some(AccidentalEnum::QuadrupleSharp),
            _ => None,
        }
    }

    fn to_modifier(&self) -> &'static str {
        match self {
            AccidentalEnum::Natural => "",
            AccidentalEnum::HalfSharp => "~",
            AccidentalEnum::Sharp => "#",
            AccidentalEnum::OneAndAHalfSharp => "#~",
            AccidentalEnum::DoubleSharp => "##",
            AccidentalEnum::TripleSharp => "###",
            AccidentalEnum::QuadrupleSharp => "####",
            AccidentalEnum::HalfFlat => "`",
            AccidentalEnum::Flat => "b",
            AccidentalEnum::OneAndAHalfFlat => "b`",
            AccidentalEnum::DoubleFlat => "bb",
            AccidentalEnum::TripleFlat => "bbb",
            AccidentalEnum::QuadrupleFlat => "bbbb",
        }
    }

    fn from_modifier(s: &str) -> Option<Self> {
        match s {
            "" => Some(AccidentalEnum::Natural),
            "~" => Some(AccidentalEnum::HalfSharp),
            "#" => Some(AccidentalEnum::Sharp),
            "#~" => Some(AccidentalEnum::OneAndAHalfSharp),
            "##" => Some(AccidentalEnum::DoubleSharp),
            "###" => Some(AccidentalEnum::TripleSharp),
            "####" => Some(AccidentalEnum::QuadrupleSharp),
            "`" => Some(AccidentalEnum::HalfFlat),
            // Written `b` here and `-` in music21; either is read.
            "b" | "-" => Some(AccidentalEnum::Flat),
            "b`" | "-`" => Some(AccidentalEnum::OneAndAHalfFlat),
            "bb" | "--" => Some(AccidentalEnum::DoubleFlat),
            "bbb" | "---" => Some(AccidentalEnum::TripleFlat),
            "bbbb" | "----" => Some(AccidentalEnum::QuadrupleFlat),
            _ => None,
        }
    }

    fn from_unicode(s: &str) -> Option<Self> {
        match s {
            "\u{1d12a}\u{1d12a}" => Some(AccidentalEnum::QuadrupleSharp),
            "\u{266f}\u{1d12a}" => Some(AccidentalEnum::TripleSharp),
            "\u{1d12a}" => Some(AccidentalEnum::DoubleSharp),
            "\u{266f}\u{1d132}" => Some(AccidentalEnum::OneAndAHalfSharp),
            "\u{266f}" => Some(AccidentalEnum::Sharp),
            "\u{1d12b}\u{1d12b}" => Some(AccidentalEnum::QuadrupleFlat),
            "\u{266d}\u{1d12b}" => Some(AccidentalEnum::TripleFlat),
            "\u{1d12b}" => Some(AccidentalEnum::DoubleFlat),
            "\u{266d}\u{1d133}" => Some(AccidentalEnum::OneAndAHalfFlat),
            "\u{266d}" => Some(AccidentalEnum::Flat),
            "\u{1d133}" => Some(AccidentalEnum::HalfFlat),
            "\u{1d132}" => Some(AccidentalEnum::HalfSharp),
            "\u{266e}" => Some(AccidentalEnum::Natural),
            _ => None,
        }
    }

    fn from_alternate_name(s: &str) -> Option<Self> {
        match s {
            "n" => Some(AccidentalEnum::Natural),
            "is" => Some(AccidentalEnum::Sharp),
            "isis" => Some(AccidentalEnum::DoubleSharp),
            "isisis" => Some(AccidentalEnum::TripleSharp),
            "isisisis" => Some(AccidentalEnum::QuadrupleSharp),
            "ih" | "quarter-sharp" | "semisharp" => Some(AccidentalEnum::HalfSharp),
            "isih" | "three-quarter-sharp" | "three-quarters-sharp" | "sesquisharp" => {
                Some(AccidentalEnum::OneAndAHalfSharp)
            }
            "b" | "es" => Some(AccidentalEnum::Flat),
            "eses" => Some(AccidentalEnum::DoubleFlat),
            "eseses" => Some(AccidentalEnum::TripleFlat),
            "eseseses" => Some(AccidentalEnum::QuadrupleFlat),
            "eh" | "quarter-flat" | "semiflat" => Some(AccidentalEnum::HalfFlat),
            "eseh" | "three-quarter-flat" | "three-quarters-flat" | "sesquiflat" => {
                Some(AccidentalEnum::OneAndAHalfFlat)
            }
            _ => None,
        }
    }

    fn from_float(f: FloatType) -> Option<Self> {
        match f {
            -4.0 => Some(AccidentalEnum::QuadrupleFlat),
            -3.0 => Some(AccidentalEnum::TripleFlat),
            -2.0 => Some(AccidentalEnum::DoubleFlat),
            -1.5 => Some(AccidentalEnum::OneAndAHalfFlat),
            -1.0 => Some(AccidentalEnum::Flat),
            -0.5 => Some(AccidentalEnum::HalfFlat),
            0.0 => Some(AccidentalEnum::Natural),
            0.5 => Some(AccidentalEnum::HalfSharp),
            1.0 => Some(AccidentalEnum::Sharp),
            1.5 => Some(AccidentalEnum::OneAndAHalfSharp),
            2.0 => Some(AccidentalEnum::DoubleSharp),
            3.0 => Some(AccidentalEnum::TripleSharp),
            4.0 => Some(AccidentalEnum::QuadrupleSharp),
            _ => None,
        }
    }

    fn from_string(s: &str) -> Option<Self> {
        AccidentalEnum::from_name(s)
            .or_else(|| AccidentalEnum::from_modifier(s))
            .or_else(|| AccidentalEnum::from_alter_str(s))
            .or_else(|| AccidentalEnum::from_unicode(s))
            .or_else(|| AccidentalEnum::from_alternate_name(s))
    }
}

/// Input accepted by [`Accidental::new`].
#[derive(Clone, Debug, PartialEq)]
pub enum AccidentalSpecifier {
    /// An accidental name, modifier, alternate name, or unicode accidental.
    Name(String),
    /// A semitone alteration such as `1.0` for sharp or `-0.5` for half-flat.
    Alter(FloatType),
    /// An existing accidental to clone.
    Accidental(Accidental),
}

impl From<&str> for AccidentalSpecifier {
    fn from(value: &str) -> Self {
        Self::Name(value.to_string())
    }
}

impl From<String> for AccidentalSpecifier {
    fn from(value: String) -> Self {
        Self::Name(value)
    }
}

impl From<i8> for AccidentalSpecifier {
    fn from(value: i8) -> Self {
        Self::Alter(value as FloatType)
    }
}

impl From<IntegerType> for AccidentalSpecifier {
    fn from(value: IntegerType) -> Self {
        Self::Alter(value as FloatType)
    }
}

impl From<FloatType> for AccidentalSpecifier {
    fn from(value: FloatType) -> Self {
        Self::Alter(value)
    }
}

impl From<Accidental> for AccidentalSpecifier {
    fn from(value: Accidental) -> Self {
        Self::Accidental(value)
    }
}

impl Display for AccidentalSpecifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name(name) => write!(f, "{name}"),
            Self::Alter(alter) => write!(f, "{alter}"),
            Self::Accidental(accidental) => write!(f, "{accidental}"),
        }
    }
}

#[derive(Clone, Debug)]
/// Symbolic and numerical accidental information for a pitch.
///
/// This mirrors the main behavior of Python music21's
/// `music21.pitch.Accidental`: a standard accidental has a `name`, `modifier`,
/// and semitone `alter`; names compare by spelling while ordering uses `alter`.
#[must_use]
pub struct Accidental {
    display_status: Option<bool>,
    display_style: DisplayStyle,

    color: Option<String>,
    /// Borrowed from the table for every accidental music21 has a name for,
    /// which is all but the ones a caller writes itself: a pitch is copied
    /// constantly, and two owned strings made every copy of one carrying an
    /// accidental cost two allocations.
    name: Cow<'static, str>,
    modifier: Cow<'static, str>,
    pub(crate) alter: FloatType,
}

impl PartialEq for Accidental {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Accidental {}

/// Hashes what equality compares, the name, so an accidental can key a map.
impl Hash for Accidental {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

/// Orders by alteration. Equality compares names, so two accidentals of one
/// alteration but different names are unordered rather than `Equal`: the
/// trait's contract, which music21's `__lt__` and `__eq__` break.
impl PartialOrd for Accidental {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        if self == other {
            return Some(std::cmp::Ordering::Equal);
        }
        self.alter
            .partial_cmp(&other.alter)
            .filter(|ordering| ordering.is_ne())
    }
}

impl FromStr for Accidental {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&str> for Accidental {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<String> for Accidental {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<IntegerType> for Accidental {
    type Error = Error;

    fn try_from(value: IntegerType) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<i8> for Accidental {
    type Error = Error;

    fn try_from(value: i8) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<FloatType> for Accidental {
    type Error = Error;

    fn try_from(value: FloatType) -> Result<Self> {
        Self::new(value)
    }
}

impl Accidental {
    /// Creates an accidental from a name, modifier, alternate name, unicode
    /// symbol, semitone alteration, or another accidental.
    pub fn new(specifier: impl Into<AccidentalSpecifier>) -> Result<Self> {
        let specifier = specifier.into();
        if let AccidentalSpecifier::Accidental(accidental) = specifier {
            return Ok(accidental);
        }

        let mut acci = Self {
            display_status: None,
            display_style: DisplayStyle::Normal,
            color: None,
            name: Cow::Borrowed(""),
            modifier: Cow::Borrowed(""),
            alter: 0.0,
        };

        acci.set_specifier(specifier, false)?;
        Ok(acci)
    }

    /// The accidental a standard name, modifier or symbol names, built
    /// without a string of any kind: everything it carries is borrowed from
    /// the table. A name music21 does not have answers `None`, which
    /// [`Accidental::new`] then reports.
    pub(crate) fn from_standard(text: &str) -> Option<Self> {
        let known = AccidentalEnum::from_string(text)?;
        Some(Self {
            display_status: None,
            display_style: DisplayStyle::Normal,
            color: None,
            name: Cow::Borrowed(known.to_name()),
            modifier: Cow::Borrowed(known.to_modifier()),
            alter: known.to_alter(),
        })
    }

    /// Changes this accidental, preserving non-standard names or alteration
    /// values in the same way Python music21's `allowNonStandardValue=True`
    /// does.
    pub fn set_allowing_non_standard_value(
        &mut self,
        specifier: impl Into<AccidentalSpecifier>,
    ) -> Result<()> {
        self.set_specifier(specifier.into(), true)
    }

    fn set_specifier(
        &mut self,
        specifier: AccidentalSpecifier,
        allow_non_standard_value: bool,
    ) -> Result<()> {
        if let AccidentalSpecifier::Accidental(accidental) = specifier {
            *self = accidental;
            return Ok(());
        }

        if let Some(accidental) = Self::specifier_to_standard(&specifier) {
            self.name = Cow::Borrowed(accidental.to_name());
            self.alter = accidental.to_alter();
            self.modifier = Cow::Borrowed(accidental.to_modifier());
            return Ok(());
        }

        if !allow_non_standard_value {
            return Err(Error::Accidental(format!(
                "{specifier} is not a supported accidental type"
            )));
        }

        match specifier {
            AccidentalSpecifier::Name(name) => self.name = Cow::Owned(name.to_lowercase()),
            AccidentalSpecifier::Alter(alter) => self.alter = alter,
            AccidentalSpecifier::Accidental(_) => unreachable!(),
        }
        Ok(())
    }

    fn specifier_to_standard(specifier: &AccidentalSpecifier) -> Option<AccidentalEnum> {
        match specifier {
            // Read as written first: a name is nearly always lowercase
            // already, and lowercasing it to find out costs an allocation
            // on the way to every accidental.
            AccidentalSpecifier::Name(name) => AccidentalEnum::from_string(name)
                .or_else(|| AccidentalEnum::from_string(&name.to_lowercase())),
            AccidentalSpecifier::Alter(alter) => AccidentalEnum::from_float(*alter),
            AccidentalSpecifier::Accidental(accidental) => {
                AccidentalEnum::from_name(accidental.name())
            }
        }
    }

    /// Returns the standard or non-standard accidental name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the semitone alteration from the natural step.
    pub fn alter(&self) -> FloatType {
        self.alter
    }

    /// Sets the semitone alteration. Standard values update `name` and
    /// `modifier`; non-standard values are preserved without changing them.
    pub fn set_alter(&mut self, alter: FloatType) -> Result<()> {
        self.set_allowing_non_standard_value(alter)
    }

    /// Returns the music21 modifier string, such as `#`, `-`, `##`, or `~`.
    pub fn modifier(&self) -> &str {
        &self.modifier
    }

    /// Returns whether this accidental describes a twelve-tone alteration.
    pub fn is_twelve_tone(&self) -> bool {
        !matches!(
            &*self.name,
            "half-sharp" | "one-and-a-half-sharp" | "half-flat" | "one-and-a-half-flat"
        )
    }

    /// Sets `alter` without updating `name` or `modifier`.
    pub fn set_alter_independently(&mut self, alter: FloatType) {
        self.alter = alter;
    }

    /// Sets the colour the accidental is written in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color = color;
    }

    /// Copies display-related settings from another accidental.
    pub fn inherit_display(&mut self, other: &Accidental) {
        self.display_status = other.display_status;
        self.display_style = other.display_style.clone();
        self.color = other.color.clone();
    }

    /// Sets the display status.
    pub fn set_display_status(&mut self, value: Option<bool>) {
        self.display_status = value;
    }

    /// Returns the display style.
    pub fn display_style(&self) -> &'static str {
        display_style_to_str(&self.display_style)
    }

    /// Sets the display style.
    pub fn set_display_style(&mut self, value: &str) -> Result<()> {
        self.display_style = display_style_from_str(value).ok_or_else(|| {
            Error::Accidental(format!(
                "Supplied display style is not supported: {value:?}"
            ))
        })?;
        Ok(())
    }

    /// Returns a natural accidental.
    pub fn natural() -> Accidental {
        let x = Accidental::new("natural");
        assert!(x.is_ok());
        match x {
            Ok(val) => val,
            Err(err) => panic!("creating a natural Accidental should never fail: {err}"),
        }
    }
}

fn display_style_to_str(value: &DisplayStyle) -> &'static str {
    match value {
        DisplayStyle::Normal => "normal",
        DisplayStyle::Parentheses => "parentheses",
        DisplayStyle::Bracket => "bracket",
        DisplayStyle::Both => "both",
    }
}

fn display_style_from_str(value: &str) -> Option<DisplayStyle> {
    match value {
        "normal" => Some(DisplayStyle::Normal),
        "parentheses" => Some(DisplayStyle::Parentheses),
        "bracket" => Some(DisplayStyle::Bracket),
        "both" => Some(DisplayStyle::Both),
        _ => None,
    }
}

impl Default for Accidental {
    fn default() -> Self {
        Self::natural()
    }
}

impl std::fmt::Display for Accidental {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[cfg(test)]
#[path = "../../tests/pitch/accidental.rs"]
mod tests;
