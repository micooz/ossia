//! What an instrument does to a stream: music21's `unbundleInstruments`,
//! `bundleInstruments`, `deduplicate` and `partitionByInstrument`.
//!
//! A note may keep the instrument that plays it as its own (music21's
//! `storedInstrument`), or a stream may hold the instrument as an element
//! of its own, in force from where it stands. These move instruments
//! between the two, fold together the instruments a part says twice, and
//! split a score into a part for each instrument playing in it.
