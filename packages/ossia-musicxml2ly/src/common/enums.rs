//! The members of music21's `common.enums`, and the hexadecimal repr its
//! `HexEnum` gives.
//!
//! The enums themselves are Python classes; what is here is their members,
//! by music21's names and values, so that anything building them builds
//! music21's.

/// A member's value: music21's enums hold text, except `GatherSpanners`,
/// two of whose members are `True` and `False`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberValue {
    /// A boolean value.
    Bool(bool),
    /// A text value.
    Text(&'static str),
}

/// One member: its name and its value.
pub type Member = (&'static str, MemberValue);

use MemberValue::{Bool, Text};

/// `ElementSearch`: the directions `getContextByClass` can search in, each
/// the name of the `Stream` method it searches with.
pub const ELEMENT_SEARCH: &[Member] = &[
    ("BEFORE", Text("getElementBefore")),
    ("AFTER", Text("getElementAfter")),
    ("AT_OR_BEFORE", Text("getElementAtOrBefore")),
    ("AT_OR_AFTER", Text("getElementAtOrAfter")),
    ("BEFORE_OFFSET", Text("getElementBeforeOffset")),
    ("AFTER_OFFSET", Text("getElementAfterOffset")),
    ("AT_OR_BEFORE_OFFSET", Text("getElementAtOrBeforeOffset")),
    ("AT_OR_AFTER_OFFSET", Text("getElementAtOrAfterOffset")),
    ("BEFORE_NOT_SELF", Text("getElementBeforeNotSelf")),
    ("AFTER_NOT_SELF", Text("getElementAfterNotSelf")),
    ("ALL", Text("all")),
];

/// `OffsetSpecial`: offsets that are not numbers.
pub const OFFSET_SPECIAL: &[Member] = &[
    ("AT_END", Text("highestTime")),
    ("LOWEST_OFFSET", Text("lowestOffset")),
    ("HIGHEST_OFFSET", Text("highestOffset")),
];

/// `GatherSpanners`: which spanners an excerpt gathers.
pub const GATHER_SPANNERS: &[Member] = &[
    ("ALL", Bool(true)),
    ("NONE", Bool(false)),
    ("COMPLETE_ONLY", Text("completeOnly")),
];

/// `AppendSpanners`: whether the spanners an object starts or ends go out
/// with it when it is written.
pub const APPEND_SPANNERS: &[Member] = &[
    ("NORMAL", Text("normal")),
    ("RELATED_ONLY", Text("related_only")),
    ("NONE", Text("none")),
];

/// `OrnamentDelay`: the delays an ornament can have that are not a length.
pub const ORNAMENT_DELAY: &[Member] = &[
    ("NO_DELAY", Text("noDelay")),
    ("DEFAULT_DELAY", Text("defaultDelay")),
];

/// `MeterDivision`: how a time signature is divided.
pub const METER_DIVISION: &[Member] = &[
    ("FAST", Text("fast")),
    ("SLOW", Text("slow")),
    ("NONE", Text("none")),
];
