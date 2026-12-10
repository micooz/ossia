//! music21's `common`: the plumbing under the rest of music21, which knows
//! nothing of music. Each module is the music21 module of the same name.

pub(crate) mod classtools;
pub(crate) mod decorators;
pub(crate) mod enums;
pub(crate) mod filetools;
pub(crate) mod formats;
pub(crate) mod misc;
pub(crate) mod numbertools;
pub(crate) mod objects;
pub(crate) mod parallel;
pub(crate) mod pathtools;
pub(crate) mod pickle;
pub(crate) mod stringtools;

/// music21's `common.DEBUG_OFF`: no debugging output.
pub const DEBUG_OFF: i64 = 0;
/// music21's `common.DEBUG_USER`: what a user would want to see.
pub const DEBUG_USER: i64 = 1;
/// music21's `common.DEBUG_DEVEL`: what a developer would.
pub const DEBUG_DEVEL: i64 = 63;
/// music21's `common.DEBUG_ALL`: everything.
pub const DEBUG_ALL: i64 = 255;
