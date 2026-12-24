use crate::files::absolute_path;
use ossia_types::{AppError, ErrorCode};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// One relative path selects the same file from disk and the bundled resources.
#[derive(Clone, Copy)]
pub(crate) struct Resource {
    pub(crate) path: &'static str,
    pub(crate) bundled: &'static [u8],
}

macro_rules! resource {
    ($path:literal) => {
        $crate::resources::Resource {
            path: $path,
            bundled: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/", $path)),
        }
    };
}
pub(crate) use resource;

impl Resource {
    pub(crate) const SKILL: Self = resource!("skill/ossia/SKILL.md");
    pub(crate) const SKILL_PIANO: Self = resource!("skill/ossia/references/piano.ly");
    pub(crate) const SKILL_SINGLE_STAFF: Self = resource!("skill/ossia/references/single-staff.ly");
    pub(crate) const SKILL_GUITAR_TAB: Self = resource!("skill/ossia/references/guitar-tab.ly");
    pub(crate) const SKILL_JIANPU: Self = resource!("skill/ossia/references/jianpu.ly");
    pub(crate) const SKILL_CHINESE_ENSEMBLE: Self =
        resource!("skill/ossia/references/chinese-ensemble.ly");
    pub(crate) const ICON: Self = resource!("assets/ossia.svg");
}

/// Source of the host integration templates shipped with the installer.
#[derive(Debug, Clone)]
pub(crate) enum ResourceSource {
    Bundled,
    Directory(PathBuf),
}

impl ResourceSource {
    pub(crate) fn directory(path: &Path) -> Result<Self, AppError> {
        Ok(Self::Directory(absolute_path(
            path,
            "integration resources",
        )?))
    }

    pub(crate) fn read_text(&self, resource: Resource) -> Result<String, AppError> {
        self.read(resource)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    pub(crate) fn read(&self, resource: Resource) -> Result<Vec<u8>, AppError> {
        match self {
            Self::Bundled => Ok(resource.bundled.to_vec()),
            Self::Directory(root) => fs::read(root.join(resource.path))
                .map_err(|error| unavailable(resource.path, error)),
        }
    }
}

fn unavailable(name: &str, error: impl std::fmt::Display) -> AppError {
    AppError::new(
        ErrorCode::UnsupportedSource,
        format!("integration resource {name} is unavailable: {error}"),
    )
}

#[cfg(test)]
#[path = "../tests/resources.rs"]
mod tests;
