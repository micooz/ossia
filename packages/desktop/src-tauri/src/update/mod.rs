use std::{fmt, io};

pub mod download;
pub mod feed;
pub mod fetch;
pub mod github;
pub mod install;
pub mod notes;
pub mod ossia;
pub mod runtime;
pub mod schedule;
pub mod service;
pub mod stage;
pub mod target;
pub mod verify;
pub mod version;

pub use service::{InstallOutcome, UpdateService};

#[derive(Debug)]
pub enum Error {
    GithubAuth,
    Other(String),
}

impl Error {
    pub fn other(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GithubAuth => formatter.write_str("GitHub rejected the configured token (HTTP 401). Replace or remove it and try again."),
            Self::Other(message) => formatter.write_str(message),
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::other(error.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::other(error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
#[path = "../../tests/update/mod.rs"]
mod tests;
