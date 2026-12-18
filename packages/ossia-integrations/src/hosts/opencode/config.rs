use super::File;
use crate::*;
use jsonc_parser::{
    cst::{CstInputValue, CstObject, CstObjectProp, CstRootNode},
    ParseOptions,
};
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "../../../tests/hosts/opencode/config.rs"]
mod tests;

pub(super) const V1: &str = "mcp.ossia";
pub(super) const V2: &str = "mcp.servers.ossia";

pub(super) struct Document {
    pub file: File,
    root: CstRootNode,
    dirty: bool,
}

fn parse(path: &Path, bytes: &[u8]) -> Result<CstRootNode, AppError> {
    let options = ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_loose_object_property_names: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    let text = std::str::from_utf8(bytes).map_err(record::storage)?;
    let root = CstRootNode::parse(text, &options).map_err(|error| {
        record::storage(format!(
            "invalid OpenCode configuration {}: {error}",
            path.display()
        ))
    })?;
    if root.object_value_or_create().is_none() {
        return Err(record::storage(format!(
            "expected an object in {}",
            path.display()
        )));
    }
    Ok(root)
}

impl Document {
    fn read(path: PathBuf) -> Result<Self, AppError> {
        // Atomic replacement must update the shared target, not unlink a user's dotfile.
        let path = if path.is_symlink() {
            path.canonicalize().map_err(record::storage)?
        } else {
            path
        };
        let file = File::read(path)?;
        let root = parse(&file.path, file.before.as_deref().unwrap_or_default())?;
        Ok(Self {
            file,
            root,
            dirty: false,
        })
    }

    // Duplicate keys are ambiguous even when the values happen to be identical.
    fn parent(&self, key: &str, create: bool) -> Result<Option<CstObject>, AppError> {
        let mut object = self.root.object_value().unwrap();
        for name in key.split('.') {
            if object
                .properties()
                .iter()
                .filter(|p| p.decoded_name().as_deref() == Some(name))
                .count()
                > 1
            {
                return Err(record::storage(format!(
                    "duplicate {name} in {}",
                    self.file.path.display()
                )));
            }
            if name == "ossia" {
                break;
            }
            if !create && object.get(name).is_none() {
                return Ok(None);
            }
            object = object.object_value_or_create(name).ok_or_else(|| {
                record::storage(format!(
                    "expected {name} to be an object in {}",
                    self.file.path.display()
                ))
            })?;
        }
        Ok(Some(object))
    }

    pub fn hash(&self, key: &str) -> Result<Option<ContentHash>, AppError> {
        let Some(prop) = self.parent(key, false)?.and_then(|obj| obj.get("ossia")) else {
            return Ok(None);
        };
        let mut value = prop
            .value()
            .and_then(|node| node.to_serde_value())
            .ok_or_else(|| record::storage(format!("invalid OpenCode entry {key}")))?;
        value.sort_all_objects();
        Ok(Some(ContentHash::of(value.to_string().as_bytes())))
    }

    pub fn servers(&self) -> Option<CstObjectProp> {
        self.root
            .object_value()?
            .object_value("mcp")?
            .get("servers")
    }

    pub fn remove_empty_servers(&mut self) {
        let Some(prop) = self.servers() else { return };
        if let Some(servers) = prop.object_value() {
            if servers.properties().is_empty()
                && !servers.children().iter().any(|node| node.is_comment())
            {
                prop.remove();
                self.dirty = true;
            }
        }
    }

    pub fn edit(&mut self, key: &str, value: Option<CstInputValue>) -> Result<(), AppError> {
        let before = self.hash(key)?;
        let Some(parent) = self.parent(key, value.is_some())? else {
            return Ok(());
        };
        match (parent.get("ossia"), value) {
            (Some(prop), Some(value)) => prop.set_value(value),
            (None, Some(value)) => {
                parent.append("ossia", value);
            }
            (Some(prop), None) => prop.remove(),
            (None, None) => return Ok(()),
        }
        let after = self.hash(key)?;
        self.dirty |= before != after;
        Ok(())
    }

    pub fn finish(mut self) -> Result<File, AppError> {
        if self.dirty {
            let bytes = self.root.to_string().into_bytes();
            parse(&self.file.path, &bytes)?;
            self.file.after = Some(bytes);
        }
        Ok(self.file)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Entry {
    pub index: usize,
    pub key: &'static str,
}

pub(super) struct Config {
    pub docs: [Document; 2],
    pub server: Entry,
    pub command: Option<Entry>,
    pub native_v2: bool,
}

impl Config {
    pub fn read(root: &Path, prefer_v2: bool) -> Result<Self, AppError> {
        let docs = [
            Document::read(root.join("opencode.json"))?,
            Document::read(root.join("opencode.jsonc"))?,
        ];
        if docs[0].file.path == docs[1].file.path {
            return Err(record::storage(
                "opencode.json and opencode.jsonc refer to the same file",
            ));
        }
        let mut server: Option<Entry> = None;
        let mut command: Option<Entry> = None;
        let mut native_v2 = false;
        let mut legacy = false;
        for (index, doc) in docs.iter().enumerate() {
            if let Some(mcp) = doc.parent(V1, false)? {
                native_v2 |= mcp.get("servers").is_some();
                legacy |= mcp
                    .properties()
                    .iter()
                    .any(|p| !matches!(p.decoded_name().as_deref(), Some("servers" | "timeout")));
            }
            for key in [V1, V2, "command.ossia", "commands.ossia"] {
                if doc.hash(key)?.is_none() {
                    continue;
                }
                let slot = if matches!(key, V1 | V2) {
                    &mut server
                } else {
                    &mut command
                };
                if let Some(other) = slot.replace(Entry { index, key }) {
                    return Err(record::storage(format!(
                        "multiple OpenCode definitions: {} ({}) and {} ({key})",
                        docs[other.index].file.path.display(),
                        other.key,
                        doc.file.path.display()
                    )));
                }
            }
        }
        let server = server.unwrap_or_else(|| Entry {
            index: usize::from(docs[1].file.before.is_some()),
            key: if native_v2 || (!legacy && prefer_v2) {
                V2
            } else {
                V1
            },
        });
        Ok(Self {
            docs,
            server,
            command,
            native_v2,
        })
    }
}
