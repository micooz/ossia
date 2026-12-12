//! The intervals this crate walks by, parsed once.
//!
//! Six modules each parsed their own copy of the same few names. They are
//! the same intervals, and a name that would not parse is a bug in this file
//! rather than in each of them.

use std::sync::LazyLock;

use super::Interval;

/// A perfect fourth upwards.
pub(crate) static PERFECT_FOURTH_UP: LazyLock<Interval> =
    LazyLock::new(|| Interval::from_name("P4").expect("P4 is a valid interval"));

/// A perfect fifth upwards.
pub(crate) static PERFECT_FIFTH_UP: LazyLock<Interval> =
    LazyLock::new(|| Interval::from_name("P5").expect("P5 is a valid interval"));

/// A perfect fifth downwards.
pub(crate) static PERFECT_FIFTH_DOWN: LazyLock<Interval> =
    LazyLock::new(|| Interval::from_name("-P5").expect("-P5 is a valid interval"));
