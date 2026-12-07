//! Agent-facing skill catalog and guarded mutations.
use super::*;

fn catalog(snapshot: &SkillsSnapshot) -> Vec<AgentSkillSummary> {
    let mut items = Vec::new();
    for group in &snapshot.groups {
        for entry in &group.skills {
            let saved = snapshot.builtin.iter().find(|skill| skill.name == entry.id);
            items.push(AgentSkillSummary {
                id: entry.id.clone(),
                builtin: true,
                title: saved.and_then(|skill| skill.title.clone()),
                description: saved
                    .map(|skill| skill.description.clone())
                    .unwrap_or_else(|| entry.description.en_us.clone()),
                localized_title: Some(entry.title.clone()),
                localized_description: Some(entry.description.clone()),
                added: saved.is_some(),
                enabled: saved.is_some_and(|skill| skill.enabled),
            });
        }
    }
    items.extend(snapshot.custom.iter().map(|skill| AgentSkillSummary {
        id: skill.name.clone(),
        builtin: false,
        title: skill.title.clone().or_else(|| Some(skill.name.clone())),
        description: skill.description.clone(),
        localized_title: None,
        localized_description: None,
        added: true,
        enabled: skill.enabled,
    }));
    items
}

/// List skills matching the requested state without their full content.
pub fn agent_list(home: &Path, filter: AgentSkillFilter) -> Result<Vec<AgentSkillSummary>> {
    Ok(catalog(&state(home)?)
        .into_iter()
        .filter(|skill| match filter {
            AgentSkillFilter::Enabled => skill.enabled,
            AgentSkillFilter::Disabled => !skill.enabled,
            AgentSkillFilter::All => true,
        })
        .collect())
}

fn detail(snapshot: &SkillsSnapshot, id: &str) -> Result<AgentSkillDetail> {
    validate_name(id)?;
    let skill = catalog(snapshot)
        .into_iter()
        .find(|item| item.id == id)
        .ok_or_else(|| invalid("Unknown skill"))?;
    let content = snapshot
        .builtin
        .iter()
        .chain(&snapshot.custom)
        .find(|item| item.name == id)
        .map(|item| item.content.clone())
        .or_else(|| {
            BUILTIN_SKILLS
                .get_file(format!("{id}/SKILL.md"))
                .and_then(|file| file.contents_utf8())
                .map(str::to_owned)
        })
        .ok_or_else(|| invalid("Unknown skill"))?;
    let content_hash = ContentHash::of(content.as_bytes());
    Ok(AgentSkillDetail {
        skill,
        content,
        content_hash,
    })
}

/// Read an installed skill or a built-in catalog skill.
pub fn agent_read(home: &Path, id: &str) -> Result<AgentSkillDetail> {
    detail(&state(home)?, id)
}

fn body(content: &str) -> Result<&str> {
    let start = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
        .ok_or_else(|| invalid("SKILL.md requires YAML frontmatter"))?;
    let mut offset = content.len() - start.len();
    for line in start.split_inclusive('\n') {
        offset += line.len();
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return Ok(content[offset..].trim_start_matches(['\r', '\n']));
        }
    }
    Err(invalid("SKILL.md requires YAML frontmatter"))
}

/// Apply an agent skill operation under the same lock used by desktop management.
pub fn agent_change(home: &Path, operation: AgentSkillChange) -> Result<serde_json::Value> {
    let groups = skill_groups()?;
    let (active, disabled, _lock) = roots(home)?;
    let before = snapshot(&active, &disabled, groups.clone())?;
    let (change, existing_id) = match operation {
        AgentSkillChange::Add { id } => (SkillsChange::Add { name: id.clone() }, Some(id)),
        AgentSkillChange::Create {
            title,
            description,
            body,
        } => (
            SkillsChange::CreateManaged {
                title,
                description,
                body,
            },
            None,
        ),
        AgentSkillChange::SetEnabled { id, enabled } => (
            SkillsChange::SetEnabled {
                name: id.clone(),
                enabled,
            },
            Some(id),
        ),
        AgentSkillChange::Update {
            id,
            expected_content_hash,
            title,
            description,
            body: new_body,
        } => {
            let current = detail(&before, &id)?;
            if !current.skill.added {
                return Err(invalid("Skill has not been added"));
            }
            if current.content_hash != expected_content_hash {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "Skill content has changed; read it again",
                ));
            }
            let data = parse(&current.content)?;
            (
                SkillsChange::UpdateManaged {
                    name: id.clone(),
                    title: title.or(data.metadata.get("ossia-title").cloned()),
                    description: description.unwrap_or(data.description),
                    body: new_body.unwrap_or(body(&current.content)?.to_owned()),
                },
                Some(id),
            )
        }
        AgentSkillChange::Delete {
            id,
            expected_content_hash,
        } => {
            let current = detail(&before, &id)?;
            if !current.skill.added {
                return Err(invalid("Skill has not been added"));
            }
            if current.content_hash != expected_content_hash {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "Skill content has changed; read it again",
                ));
            }
            (
                if current.skill.builtin {
                    SkillsChange::Remove { name: id.clone() }
                } else {
                    SkillsChange::Delete { name: id.clone() }
                },
                Some(id),
            )
        }
    };
    let removed = matches!(
        &change,
        SkillsChange::Remove { .. } | SkillsChange::Delete { .. }
    );
    let after = change_locked(&active, &disabled, groups, change)?;
    let id = existing_id
        .or_else(|| {
            after
                .custom
                .iter()
                .find(|skill| {
                    !before
                        .custom
                        .iter()
                        .any(|previous| previous.name == skill.name)
                })
                .map(|skill| skill.name.clone())
        })
        .ok_or_else(|| storage("Created skill not found"))?;
    if removed {
        crate::value(serde_json::json!({"id": id, "deleted": true}))
    } else {
        crate::value(detail(&after, &id)?)
    }
}
