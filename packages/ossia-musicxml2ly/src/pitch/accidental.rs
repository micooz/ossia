use crate::defaults::{FloatType, IntegerType};
use crate::display::{DisplayLocation, DisplaySize, DisplayStyle, DisplayType};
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

    const fn to_unicode(&self) -> &'static str {
        match self {
            AccidentalEnum::QuadrupleSharp => "\u{1d12a}\u{1d12a}",
            AccidentalEnum::TripleSharp => "\u{266f}\u{1d12a}",
            AccidentalEnum::DoubleSharp => "\u{1d12a}",
            AccidentalEnum::OneAndAHalfSharp => "\u{266f}\u{1d132}",
            AccidentalEnum::Sharp => "\u{266f}",
            AccidentalEnum::HalfSharp => "\u{1d132}",
            AccidentalEnum::QuadrupleFlat => "\u{1d12b}\u{1d12b}",
            // A triple flat is a flat plus a double flat, as a triple sharp is
            // a sharp plus a double sharp; the half flat and the one-and-a-half
            // flat take QUARTER TONE FLAT rather than the sharp of that name.
            // Upstream fixed these in 11.0.0b9 -- before it, thirteen
            // accidentals collapsed onto eleven spellings.
            AccidentalEnum::TripleFlat => "\u{266d}\u{1d12b}",
            AccidentalEnum::DoubleFlat => "\u{1d12b}",
            AccidentalEnum::OneAndAHalfFlat => "\u{266d}\u{1d133}",
            AccidentalEnum::Flat => "\u{266d}",
            AccidentalEnum::HalfFlat => "\u{1d133}",
            AccidentalEnum::Natural => "\u{266e}",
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

/// Input accepted by [`Accidental::new`] and [`Accidental::set`].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

/// One part of an [`Accidental`], for [`Accidental::set_attribute_independently`].
/// music21 names the part with a string and raises on any other name; here the
/// three writable parts are the only ones that can be spelled.
#[derive(Clone, Debug, PartialEq)]
pub enum AccidentalAttribute {
    /// The accidental's name, such as `"sori"`.
    Name(String),
    /// The semitone alteration.
    Alter(FloatType),
    /// The written modifier, such as `"#"`.
    Modifier(String),
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Symbolic and numerical accidental information for a pitch.
///
/// This mirrors the main behavior of Python music21's
/// `music21.pitch.Accidental`: a standard accidental has a `name`, `modifier`,
/// and semitone `alter`; names compare by spelling while ordering uses `alter`.
#[must_use]
pub struct Accidental {
    display_type: DisplayType,
    display_status: Option<bool>,
    display_style: DisplayStyle,
    display_size: DisplaySize,
    display_location: DisplayLocation,
    #[cfg_attr(feature = "serde", serde(default))]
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
            display_type: DisplayType::Normal,
            display_status: None,
            display_style: DisplayStyle::Normal,
            display_size: DisplaySize::Full,
            display_location: DisplayLocation::Normal,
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
            display_type: DisplayType::Normal,
            display_status: None,
            display_style: DisplayStyle::Normal,
            display_size: DisplaySize::Full,
            display_location: DisplayLocation::Normal,
            color: None,
            name: Cow::Borrowed(known.to_name()),
            modifier: Cow::Borrowed(known.to_modifier()),
            alter: known.to_alter(),
        })
    }

    /// Returns the standard accidental names known to music21.
    pub fn list_names() -> Vec<&'static str> {
        let mut names = [
            "double-flat",
            "double-sharp",
            "flat",
            "half-flat",
            "half-sharp",
            "natural",
            "one-and-a-half-flat",
            "one-and-a-half-sharp",
            "quadruple-flat",
            "quadruple-sharp",
            "sharp",
            "triple-flat",
            "triple-sharp",
        ];
        names.sort_unstable();
        names.to_vec()
    }

    /// Returns whether `name` is a supported accidental name, modifier, or
    /// alternate music21/LilyPond-style accidental name.
    pub fn is_valid_name(name: &str) -> bool {
        AccidentalEnum::from_string(&name.to_lowercase()).is_some()
    }

    /// Converts a supported accidental spelling to its standard music21 name.
    pub fn standardize_name(name: &str) -> Result<String> {
        AccidentalEnum::from_string(&name.to_lowercase())
            .map(|accidental| accidental.to_name().to_string())
            .ok_or_else(|| {
                Error::Accidental(format!("'{name}' is not a supported accidental type"))
            })
    }

    /// Changes this accidental to a supported accidental.
    pub fn set(&mut self, specifier: impl Into<AccidentalSpecifier>) -> Result<()> {
        self.set_specifier(specifier.into(), false)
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

    /// Sets the accidental name. Standard names update `alter` and `modifier`;
    /// non-standard names are preserved without changing them.
    pub fn set_name(&mut self, name: impl Into<String>) -> Result<()> {
        self.set_allowing_non_standard_value(name.into())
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

    /// Sets the modifier. Unknown modifiers are preserved without changing the
    /// name or alteration, matching Python music21.
    pub fn set_modifier(&mut self, modifier: impl Into<String>) {
        let modifier = modifier.into();
        if let Some(accidental) = AccidentalEnum::from_modifier(&modifier) {
            self.name = Cow::Borrowed(accidental.to_name());
            self.alter = accidental.to_alter();
            self.modifier = Cow::Borrowed(accidental.to_modifier());
        } else {
            self.modifier = Cow::Owned(modifier);
        }
    }

    /// Returns a unicode representation of the accidental.
    pub fn unicode(&self) -> String {
        AccidentalEnum::from_modifier(&self.modifier)
            .map(|accidental| accidental.to_unicode().to_string())
            .unwrap_or_else(|| self.modifier.to_string())
    }

    /// Returns the most complete accidental name. This is currently the same as
    /// [`Self::name`], like Python music21.
    pub fn full_name(&self) -> &str {
        self.name()
    }

    /// Returns whether this accidental describes a twelve-tone alteration.
    pub fn is_twelve_tone(&self) -> bool {
        !matches!(
            &*self.name,
            "half-sharp" | "one-and-a-half-sharp" | "half-flat" | "one-and-a-half-flat"
        )
    }

    /// Sets `name` without updating `alter` or `modifier`.
    pub fn set_name_independently(&mut self, name: impl Into<String>) {
        self.name = Cow::Owned(name.into());
    }

    /// Sets `alter` without updating `name` or `modifier`.
    pub fn set_alter_independently(&mut self, alter: FloatType) {
        self.alter = alter;
    }

    /// Sets `modifier` without updating `name` or `alter`.
    pub fn set_modifier_independently(&mut self, modifier: impl Into<String>) {
        self.modifier = Cow::Owned(modifier.into());
    }

    /// Writes one part of the accidental without the other two following
    /// it: music21's `setAttributeIndependently`. Setting the name normally
    /// resets the alteration and modifier to match, and this is how music21
    /// builds an accidental whose parts disagree, such as a `sori`.
    pub fn set_attribute_independently(&mut self, attribute: AccidentalAttribute) {
        match attribute {
            AccidentalAttribute::Name(name) => self.set_name_independently(name),
            AccidentalAttribute::Alter(alter) => self.set_alter_independently(alter),
            AccidentalAttribute::Modifier(modifier) => self.set_modifier_independently(modifier),
        }
    }

    /// The colour the accidental is written in, if one was said: music21
    /// keeps this on the accidental's style.
    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// Sets the colour the accidental is written in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color = color;
    }

    /// Copies display-related settings from another accidental.
    pub fn inherit_display(&mut self, other: &Accidental) {
        self.display_type = other.display_type.clone();
        self.display_status = other.display_status;
        self.display_style = other.display_style.clone();
        self.display_size = other.display_size.clone();
        self.display_location = other.display_location.clone();
        self.color = other.color.clone();
    }

    /// Returns the accidental display type.
    pub fn display_type(&self) -> &'static str {
        display_type_to_str(&self.display_type)
    }

    /// Sets the accidental display type.
    pub fn set_display_type(&mut self, value: &str) -> Result<()> {
        self.display_type = display_type_from_str(value).ok_or_else(|| {
            Error::Accidental(format!("Supplied display type is not supported: '{value}'"))
        })?;
        Ok(())
    }

    /// Returns whether notation processing has decided to display this
    /// accidental. `None` means no decision has been made.
    pub fn display_status(&self) -> Option<bool> {
        self.display_status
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

    /// Returns the display size.
    pub fn display_size(&self) -> String {
        display_size_to_string(&self.display_size)
    }

    /// Sets the display size.
    pub fn set_display_size(&mut self, value: &str) -> Result<()> {
        self.display_size = display_size_from_str(value)?;
        Ok(())
    }

    /// Returns the display location.
    pub fn display_location(&self) -> &'static str {
        display_location_to_str(&self.display_location)
    }

    /// Sets the display location.
    pub fn set_display_location(&mut self, value: &str) -> Result<()> {
        self.display_location = display_location_from_str(value).ok_or_else(|| {
            Error::Accidental(format!(
                "Supplied display location is not supported: {value:?}"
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

    /// Returns a flat accidental.
    pub fn flat() -> Accidental {
        let x = Accidental::new("flat");
        assert!(x.is_ok());
        match x {
            Ok(val) => val,
            Err(err) => panic!("creating a flat Accidental should never fail: {err}"),
        }
    }

    /// Returns a sharp accidental.
    pub fn sharp() -> Accidental {
        let x = Accidental::new("sharp");
        assert!(x.is_ok());
        match x {
            Ok(val) => val,
            Err(err) => panic!("creating a sharp Accidental should never fail: {err}"),
        }
    }
}

fn display_type_to_str(value: &DisplayType) -> &'static str {
    match value {
        DisplayType::Normal => "normal",
        DisplayType::Always => "always",
        DisplayType::Never => "never",
        DisplayType::UnlessRepeated => "unless-repeated",
        DisplayType::EvenTied => "even-tied",
        DisplayType::IfAbsolutelyNecessary => "if-absolutely-necessary",
    }
}

fn display_type_from_str(value: &str) -> Option<DisplayType> {
    match value {
        "normal" => Some(DisplayType::Normal),
        "always" => Some(DisplayType::Always),
        "never" => Some(DisplayType::Never),
        "unless-repeated" => Some(DisplayType::UnlessRepeated),
        "even-tied" => Some(DisplayType::EvenTied),
        "if-absolutely-necessary" => Some(DisplayType::IfAbsolutelyNecessary),
        _ => None,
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

fn display_size_to_string(value: &DisplaySize) -> String {
    match value {
        DisplaySize::Full => "full".to_string(),
        DisplaySize::Cue => "cue".to_string(),
        DisplaySize::Large => "large".to_string(),
        DisplaySize::Percentage(percentage) => percentage.to_string(),
    }
}

fn display_size_from_str(value: &str) -> Result<DisplaySize> {
    match value {
        "full" => Ok(DisplaySize::Full),
        "cue" => Ok(DisplaySize::Cue),
        "large" => Ok(DisplaySize::Large),
        _ => value
            .parse::<FloatType>()
            .map(DisplaySize::Percentage)
            .map_err(|_| {
                Error::Accidental(format!("Supplied display size is not supported: {value:?}"))
            }),
    }
}

fn display_location_to_str(value: &DisplayLocation) -> &'static str {
    match value {
        DisplayLocation::Normal => "normal",
        DisplayLocation::Above => "above",
        DisplayLocation::Ficta => "ficta",
        DisplayLocation::Below => "below",
    }
}

fn display_location_from_str(value: &str) -> Option<DisplayLocation> {
    match value {
        "normal" => Some(DisplayLocation::Normal),
        "above" => Some(DisplayLocation::Above),
        "ficta" => Some(DisplayLocation::Ficta),
        "below" => Some(DisplayLocation::Below),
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
