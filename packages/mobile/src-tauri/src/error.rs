use serde::Serialize;
use std::io;

/// Codes shared by link validation, native storage and the localized interface.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Error {
    Unauthorized,
    Expired,
    Denied,
    Invalid,
    Loopback,
    Unsupported,
    Unavailable,
    Interrupted,
    Ambiguous,
    SourceChanged,
    Incompatible,
    Unverified,
    VersionChanged,
    Rejected,
    Incomplete,
    SoundMissing,
    SoundDisabled,
    Corrupt,
    Storage,
    NoSpace,
    Busy,
    Protected,
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::NoSpace,
            _ => Self::Storage,
        }
    }
}
