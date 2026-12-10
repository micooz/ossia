//! music21's `common.fileTools`, as far as it is not about Python objects.

/// The most bytes music21 will uncompress from one member of a compressed
/// file: 256 MiB.
pub const MAX_UNCOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

/// How much is read at a time.
const CHUNK: usize = 1024 * 1024;
