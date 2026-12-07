//! Local skill storage shared by the desktop window and agent guide.
use crate::{
    invalid, storage, AgentSkillChange, AgentSkillDetail, AgentSkillFilter, AgentSkillSummary,
    AppError, BuiltinSkillGroup, ContentHash, CustomSkill, ErrorCode, Result, SkillsChange,
    SkillsSnapshot,
};
use fs2::FileExt;
use include_dir::{include_dir, Dir};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

static BUILTIN_SKILLS: Dir<'_> = include_dir!("$OUT_DIR/builtin-skills");
const MARKER: &str = ".ossia-managed";

#[derive(Deserialize)]
struct Frontmatter {
    name: String,
    description: String,
    #[serde(default)]
    metadata: std::collections::HashMap<String, String>,
}

#[derive(Deserialize)]
struct SkillIndex {
    groups: Vec<BuiltinSkillGroup>,
}

fn skill_groups() -> Result<Vec<BuiltinSkillGroup>> {
    let index: SkillIndex = toml::from_str(include_str!("../../../resources/skills/index.toml"))
        .map_err(|error| storage(format!("Invalid built-in skill index: {error}")))?;
    let mut categories = std::collections::HashSet::new();
    let mut skills = std::collections::HashSet::new();
    for group in &index.groups {
        if !categories.insert(group.category) {
            return Err(storage("Duplicate category in built-in skill index"));
        }
        for skill in &group.skills {
            let name = &skill.id;
            validate_name(name)?;
            if skill.turns.is_empty() {
                return Err(storage(format!("Missing demonstration turns: {name}")));
            }
            if skill
                .turns
                .iter()
                .any(|turn| turn.score_image.is_some() != turn.score_title.is_some())
            {
                return Err(storage(format!("Incomplete demonstration score: {name}")));
            }
            if (!skill.attachment_preview.is_empty() && skill.attachment.is_none())
                || skill.turns.iter().any(|turn| {
                    turn.file_previews.iter().any(|preview| {
                        preview.pages.is_empty() || !turn.files.contains(&preview.name)
                    })
                })
            {
                return Err(storage(format!(
                    "Invalid demonstration file preview: {name}"
                )));
            }
            if !skills.insert(name) {
                return Err(storage("Duplicate skill in built-in skill index"));
            }
            if BUILTIN_SKILLS
                .get_file(format!("{name}/SKILL.md"))
                .is_none()
            {
                return Err(storage(format!(
                    "Missing built-in skill file: {name}/SKILL.md"
                )));
            }
        }
    }
    Ok(index.groups)
}

fn validate_name(name: &str) -> Result<()> {
    let reserved = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
        "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    if name.is_empty()
        || name.len() > 64
        || name.starts_with('-')
        || name.ends_with('-')
        || name.contains("--")
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || reserved.contains(&name)
    {
        return Err(invalid(
            "Skill name must contain lowercase letters, numbers, and single hyphens",
        ));
    }
    Ok(())
}

fn parse(content: &str) -> Result<Frontmatter> {
    let content = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
        .ok_or_else(|| invalid("SKILL.md requires YAML frontmatter"))?;
    let mut lines = content.split_inclusive('\n');
    let mut yaml = String::new();
    let mut found = false;
    for line in lines.by_ref() {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            found = true;
            break;
        }
        yaml.push_str(line);
    }
    if !found || lines.collect::<String>().trim().is_empty() {
        return Err(invalid("SKILL.md requires frontmatter and instructions"));
    }
    let data: Frontmatter = serde_saphyr::from_str(&yaml)
        .map_err(|e| invalid(format!("Invalid skill frontmatter: {e}")))?;
    validate_name(&data.name)?;
    if data.description.trim().is_empty() || data.description.chars().count() > 1024 {
        return Err(invalid("Skill description must contain 1–1024 characters"));
    }
    Ok(data)
}

fn managed_content(
    existing: Option<&str>,
    name: &str,
    title: Option<&str>,
    description: &str,
    body: &str,
) -> Result<String> {
    if title.is_some_and(|value| value.trim().is_empty()) {
        return Err(invalid("Skill title must not be empty"));
    }
    let mut fields = if let Some(content) = existing {
        parse(content)?;
        let content = content
            .strip_prefix("---\n")
            .or_else(|| content.strip_prefix("---\r\n"))
            .ok_or_else(|| invalid("SKILL.md requires YAML frontmatter"))?;
        let yaml = content
            .split_inclusive('\n')
            .take_while(|line| line.trim_end_matches(['\r', '\n']) != "---")
            .collect::<String>();
        serde_saphyr::from_str::<serde_json::Map<String, serde_json::Value>>(&yaml)
            .map_err(|error| invalid(format!("Invalid skill frontmatter: {error}")))?
    } else {
        serde_json::Map::new()
    };
    fields.insert("name".into(), name.into());
    fields.insert("description".into(), description.trim().into());
    if let Some(title) = title {
        let metadata = fields
            .entry("metadata")
            .or_insert_with(|| serde_json::json!({}));
        let metadata = metadata
            .as_object_mut()
            .ok_or_else(|| invalid("Invalid skill metadata"))?;
        metadata.insert("ossia-title".into(), title.trim().into());
    }
    let yaml = serde_saphyr::to_string(&fields).map_err(storage)?;
    let result = format!("---\n{}---\n\n{}", yaml, body);
    parse(&result)?;
    Ok(result)
}

fn real_directory(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => Ok(()),
        Ok(_) => Err(storage(format!(
            "{} must be a real directory",
            path.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(path).map_err(storage)
        }
        Err(error) => Err(storage(error)),
    }
}

fn roots(home: &Path) -> Result<(PathBuf, PathBuf, fs::File)> {
    fs::create_dir_all(home).map_err(storage)?;
    let lock_path = home.join("skills.lock");
    if let Ok(meta) = fs::symlink_metadata(&lock_path) {
        if !meta.is_file() || meta.file_type().is_symlink() {
            return Err(invalid("Skill lock must be a regular file"));
        }
    }
    let mut options = fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let lock = options.open(lock_path).map_err(storage)?;
    lock.lock_exclusive().map_err(storage)?;
    let active = home.join("skills");
    let disabled = home.join("skills-disabled");
    real_directory(&active)?;
    real_directory(&disabled)?;
    for root in [&active, &disabled] {
        for entry in fs::read_dir(root).map_err(storage)? {
            let entry = entry.map_err(storage)?;
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".ossia-deleting-")
                && owned(&entry.path(), "deleting").is_ok()
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    Ok((active, disabled, lock))
}

fn exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(storage(error)),
    }
}

fn owned(path: &Path, kind: &str) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(storage)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(invalid("Skill directory is not managed by Ossia"));
    }
    let marker = path.join(MARKER);
    let meta = fs::symlink_metadata(&marker).map_err(storage)?;
    if !meta.is_file()
        || meta.file_type().is_symlink()
        || fs::read_to_string(marker).map_err(storage)? != kind
    {
        return Err(invalid("Skill directory is not managed by Ossia"));
    }
    Ok(())
}

fn skill_content(path: &Path) -> Result<String> {
    let file = path.join("SKILL.md");
    let meta = fs::symlink_metadata(&file).map_err(storage)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(invalid("SKILL.md must be a regular file"));
    }
    fs::read_to_string(file).map_err(storage)
}

fn rename_unoccupied(source: &Path, destination: &Path) -> Result<()> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let result = rustix::fs::renameat_with(
        rustix::fs::CWD,
        source,
        rustix::fs::CWD,
        destination,
        rustix::fs::RenameFlags::NOREPLACE,
    )
    .map_err(std::io::Error::from);
    #[cfg(windows)]
    let result = {
        use std::os::windows::ffi::OsStrExt;
        let from: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = destination
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        // SAFETY: Both buffers are NUL-terminated and remain alive for the call.
        if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(from.as_ptr(), to.as_ptr()) }
            == 0
        {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let result = fs::rename(source, destination);
    result.map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            invalid("A skill with this name already exists")
        } else {
            storage(error)
        }
    })
}

fn publish(root: &Path, name: &str, content: &str, kind: &str) -> Result<()> {
    let destination = root.join(name);
    if exists(&destination)? {
        return Err(invalid("A skill with this name already exists"));
    }
    let temp = tempfile::Builder::new()
        .prefix(".ossia-skill-")
        .tempdir_in(root)
        .map_err(storage)?;
    fs::write(temp.path().join("SKILL.md"), content).map_err(storage)?;
    fs::write(temp.path().join(MARKER), kind).map_err(storage)?;
    rename_unoccupied(temp.path(), &destination)?;
    Ok(())
}

fn remove_managed(root: &Path, name: &str, kind: &str) -> Result<()> {
    let path = root.join(name);
    owned(&path, kind)?;
    // Publish deletion with a rename so a failed cleanup cannot leave a partial skill.
    let pending = tempfile::Builder::new()
        .prefix(".ossia-deleting-")
        .tempdir_in(root)
        .map_err(storage)?;
    fs::write(pending.path().join(MARKER), "deleting").map_err(storage)?;
    fs::rename(path, pending.path().join("skill")).map_err(storage)?;
    Ok(())
}

fn snapshot(
    active: &Path,
    disabled: &Path,
    groups: Vec<BuiltinSkillGroup>,
) -> Result<SkillsSnapshot> {
    let mut added = Vec::new();
    let mut builtin = Vec::new();
    let mut custom = Vec::new();
    for (root, enabled) in [(active, true), (disabled, false)] {
        for entry in fs::read_dir(root).map_err(storage)? {
            let entry = entry.map_err(storage)?;
            let name = entry.file_name().to_string_lossy().to_string();
            if validate_name(&name).is_err() {
                continue;
            }
            let path = entry.path();
            let is_builtin =
                BUILTIN_SKILLS.get_dir(&name).is_some() && owned(&path, "builtin").is_ok();
            if is_builtin || owned(&path, "custom").is_ok() {
                let content = skill_content(&path)?;
                let data = parse(&content)?;
                if data.name != name {
                    return Err(invalid("Skill name does not match its directory"));
                }
                let skill = CustomSkill {
                    name: name.clone(),
                    title: data.metadata.get("ossia-title").cloned(),
                    description: data.description,
                    default_description: if is_builtin {
                        let file = BUILTIN_SKILLS
                            .get_file(format!("{name}/SKILL.md"))
                            .ok_or_else(|| storage("Missing built-in skill"))?;
                        Some(
                            parse(
                                file.contents_utf8()
                                    .ok_or_else(|| storage("Invalid built-in skill"))?,
                            )?
                            .description,
                        )
                    } else {
                        None
                    },
                    content,
                    enabled,
                };
                if is_builtin {
                    added.push(name);
                    builtin.push(skill);
                } else {
                    custom.push(skill);
                }
            }
        }
    }
    added.sort();
    custom.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(SkillsSnapshot {
        added,
        builtin,
        custom,
        groups,
    })
}

/// Read locally managed skills without starting the backend service.
pub fn state(home: &Path) -> Result<SkillsSnapshot> {
    let groups = skill_groups()?;
    let (active, disabled, _lock) = roots(home)?;
    snapshot(&active, &disabled, groups)
}

/// Apply a single serialized skill mutation.
pub fn change(home: &Path, change: SkillsChange) -> Result<SkillsSnapshot> {
    let groups = skill_groups()?;
    let (active, disabled, _lock) = roots(home)?;
    change_locked(&active, &disabled, groups, change)
}

fn change_locked(
    active: &Path,
    disabled: &Path,
    groups: Vec<BuiltinSkillGroup>,
    change: SkillsChange,
) -> Result<SkillsSnapshot> {
    match change {
        SkillsChange::Add { name } => {
            validate_name(&name)?;
            let file = BUILTIN_SKILLS
                .get_file(format!("{name}/SKILL.md"))
                .ok_or_else(|| invalid("Unknown built-in skill"))?;
            if exists(&disabled.join(&name))? {
                return Err(invalid("A skill with this name already exists"));
            }
            let content = file
                .contents_utf8()
                .ok_or_else(|| invalid("Invalid built-in skill"))?;
            publish(active, &name, content, "builtin")?;
        }
        SkillsChange::Remove { name } => {
            validate_name(&name)?;
            if BUILTIN_SKILLS.get_dir(&name).is_none() {
                return Err(invalid("Unknown built-in skill"));
            }
            let root = if exists(&active.join(&name))? {
                &active
            } else {
                &disabled
            };
            remove_managed(root, &name, "builtin")?;
        }
        SkillsChange::Create { content } => {
            let data = parse(&content)?;
            if BUILTIN_SKILLS.get_dir(&data.name).is_some() || exists(&disabled.join(&data.name))? {
                return Err(invalid("A skill with this name already exists"));
            }
            publish(active, &data.name, &content, "custom")?;
        }
        SkillsChange::CreateManaged {
            title,
            description,
            body,
        } => {
            let name = format!("custom-{}", uuid::Uuid::new_v4().simple());
            let content = managed_content(None, &name, Some(&title), &description, &body)?;
            if exists(&disabled.join(&name))? {
                return Err(invalid("A skill with this name already exists"));
            }
            publish(active, &name, &content, "custom")?;
        }
        SkillsChange::UpdateManaged {
            name,
            title,
            description,
            body,
        } => {
            validate_name(&name)?;
            let root = if exists(&active.join(&name))? {
                &active
            } else {
                &disabled
            };
            let source = root.join(&name);
            let builtin = BUILTIN_SKILLS.get_dir(&name).is_some();
            owned(&source, if builtin { "builtin" } else { "custom" })?;
            let existing = skill_content(&source)?;
            let content = managed_content(
                Some(&existing),
                &name,
                title.as_deref(),
                &description,
                &body,
            )?;
            use std::io::Write;
            let mut temp = tempfile::NamedTempFile::new_in(root).map_err(storage)?;
            temp.write_all(content.as_bytes()).map_err(storage)?;
            temp.persist(source.join("SKILL.md"))
                .map_err(|error| storage(error.error))?;
        }
        SkillsChange::Update { name, content } => {
            use std::io::Write;
            validate_name(&name)?;
            let data = parse(&content)?;
            let root = if exists(&active.join(&name))? {
                &active
            } else {
                &disabled
            };
            let source = root.join(&name);
            let builtin = BUILTIN_SKILLS.get_dir(&name).is_some();
            owned(&source, if builtin { "builtin" } else { "custom" })?;
            if builtin && data.name != name {
                return Err(invalid("Built-in skill name cannot be changed"));
            }
            skill_content(&source)?;
            if data.name != name
                && (BUILTIN_SKILLS.get_dir(&data.name).is_some()
                    || exists(&active.join(&data.name))?
                    || exists(&disabled.join(&data.name))?)
            {
                return Err(invalid("A skill with this name already exists"));
            }
            let mut temp = tempfile::NamedTempFile::new_in(root).map_err(storage)?;
            temp.write_all(content.as_bytes()).map_err(storage)?;
            let destination = root.join(&data.name);
            if data.name != name {
                rename_unoccupied(&source, &destination)?;
            }
            if let Err(error) = temp.persist(destination.join("SKILL.md")) {
                if data.name != name {
                    fs::rename(&destination, &source).map_err(storage)?;
                }
                return Err(storage(error.error));
            }
        }
        SkillsChange::SetEnabled { name, enabled } => {
            validate_name(&name)?;
            let (from, to) = if enabled {
                (&disabled, &active)
            } else {
                (&active, &disabled)
            };
            let source = from.join(&name);
            let kind = if BUILTIN_SKILLS.get_dir(&name).is_some() {
                "builtin"
            } else {
                "custom"
            };
            owned(&source, kind)?;
            if exists(&to.join(&name))? {
                return Err(invalid("A skill with this name already exists"));
            }
            rename_unoccupied(&source, &to.join(name))?;
        }
        SkillsChange::Delete { name } => {
            validate_name(&name)?;
            let root = if exists(&active.join(&name))? {
                &active
            } else {
                &disabled
            };
            remove_managed(root, &name, "custom")?;
        }
    }
    snapshot(active, disabled, groups)
}

mod agent;
pub use agent::{agent_change, agent_list, agent_read};

#[cfg(test)]
#[path = "../../../tests/agent/skills/mod.rs"]
mod tests;
