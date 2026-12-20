use super::*;

mod chinese;
mod drums;

const CUSTOM: &str =
    "---\nname: my-skill\ndescription: Helps with scores.\n---\n\n# Instructions\nDo the task.\n";

#[test]
fn merged_practice_skill_preserves_existing_installation() {
    let dir = tempfile::tempdir().unwrap();
    change(
        dir.path(),
        SkillsChange::Add {
            name: "practice-plan".into(),
        },
    )
    .unwrap();
    let snapshot = state(dir.path()).unwrap();
    assert!(!snapshot
        .groups
        .iter()
        .flat_map(|group| &group.skills)
        .any(|skill| skill.id == "practice-plan"));
    assert!(snapshot
        .builtin
        .iter()
        .any(|skill| skill.name == "practice-plan"));
    change(
        dir.path(),
        SkillsChange::Remove {
            name: "practice-plan".into(),
        },
    )
    .unwrap();
}

#[test]
fn agent_management_reads_changes_and_rejects_stale_writes() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let catalog = agent_list(home, AgentSkillFilter::All).unwrap();
    let indexed: Vec<_> = skill_groups()
        .unwrap()
        .into_iter()
        .flat_map(|group| group.skills.into_iter().map(|skill| skill.id))
        .collect();
    assert_eq!(
        catalog.iter().map(|item| &item.id).collect::<Vec<_>>(),
        indexed.iter().collect::<Vec<_>>()
    );
    assert!(catalog.iter().all(|item| !item.added));
    let original = agent_read(home, "create-score").unwrap();
    assert!(!original.skill.added);
    let added = agent_change(
        home,
        AgentSkillChange::Add {
            id: "create-score".into(),
        },
    )
    .unwrap();
    assert_eq!(added["skill"]["added"], true);
    let created = agent_change(
        home,
        AgentSkillChange::Create {
            title: "测试技能".into(),
            description: "测试描述".into(),
            body: "# 说明\n执行任务".into(),
        },
    )
    .unwrap();
    let id = created["skill"]["id"].as_str().unwrap().to_owned();
    let original = agent_read(home, &id).unwrap();
    let updated = agent_change(
        home,
        AgentSkillChange::Update {
            id: id.clone(),
            expected_content_hash: original.content_hash.clone(),
            title: Some("New title".into()),
            description: None,
            body: None,
        },
    )
    .unwrap();
    assert_eq!(updated["skill"]["title"], "New title");
    assert!(updated["content"].as_str().unwrap().contains("执行任务"));
    let stale = agent_change(
        home,
        AgentSkillChange::Delete {
            id: id.clone(),
            expected_content_hash: original.content_hash,
        },
    )
    .unwrap_err();
    assert_eq!(stale.code, ErrorCode::Conflict);
    agent_change(
        home,
        AgentSkillChange::SetEnabled {
            id: id.clone(),
            enabled: false,
        },
    )
    .unwrap();
    let disabled = agent_read(home, &id).unwrap();
    assert!(!disabled.skill.enabled);
    fs::write(
        home.join("skills-disabled").join(&id).join("extra"),
        "attached",
    )
    .unwrap();
    agent_change(
        home,
        AgentSkillChange::Delete {
            id: id.clone(),
            expected_content_hash: disabled.content_hash,
        },
    )
    .unwrap();
    assert!(!home.join("skills-disabled").join(&id).exists());
    let builtin = agent_read(home, "create-score").unwrap();
    agent_change(
        home,
        AgentSkillChange::Delete {
            id: "create-score".into(),
            expected_content_hash: builtin.content_hash,
        },
    )
    .unwrap();
    assert!(!agent_read(home, "create-score").unwrap().skill.added);
    assert!(agent_read(home, "../other").is_err());
}

#[test]
fn agent_cannot_manage_unowned_skill_directories() {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir(home.path().join("skills")).unwrap();
    fs::create_dir(home.path().join("skills/create-score")).unwrap();
    fs::write(home.path().join("skills/create-score/keep"), "external").unwrap();
    assert!(agent_change(
        home.path(),
        AgentSkillChange::Add {
            id: "create-score".into()
        }
    )
    .is_err());
    assert!(agent_change(
        home.path(),
        AgentSkillChange::SetEnabled {
            id: "create-score".into(),
            enabled: false
        }
    )
    .is_err());
    assert!(home.path().join("skills/create-score/keep").exists());
}

#[test]
fn managed_titles_preserve_ids_and_other_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let first = change(
        home,
        SkillsChange::CreateManaged {
            title: "和声分析助手".into(),
            description: "分析和声".into(),
            body: "# 指南\n执行分析".into(),
        },
    )
    .unwrap();
    let skill = &first.custom[0];
    let name = skill.name.clone();
    assert!(name.starts_with("custom-"));
    assert_eq!(skill.title.as_deref(), Some("和声分析助手"));
    assert_eq!(parse(&skill.content).unwrap().name, name);
    let file = home.join("skills").join(&name).join("SKILL.md");
    assert!(file.exists());
    change(
        home,
        SkillsChange::SetEnabled {
            name: name.clone(),
            enabled: false,
        },
    )
    .unwrap();
    let updated = change(
        home,
        SkillsChange::UpdateManaged {
            name: name.clone(),
            title: Some("Harmony Helper".into()),
            description: "分析和声".into(),
            body: "更新的内容".into(),
        },
    )
    .unwrap();
    assert_eq!(updated.custom[0].name, name);
    assert_eq!(updated.custom[0].title.as_deref(), Some("Harmony Helper"));
    assert!(!updated.custom[0].enabled);
    assert_eq!(
        state(home).unwrap().custom[0].title.as_deref(),
        Some("Harmony Helper")
    );

    change(
        home,
        SkillsChange::Create {
            content: CUSTOM.into(),
        },
    )
    .unwrap();
    assert_eq!(
        state(home)
            .unwrap()
            .custom
            .iter()
            .find(|s| s.name == "my-skill")
            .unwrap()
            .title,
        None
    );
    change(
        home,
        SkillsChange::UpdateManaged {
            name: "my-skill".into(),
            title: Some("旧技能".into()),
            description: "说明".into(),
            body: "内容".into(),
        },
    )
    .unwrap();
    assert!(home.join("skills/my-skill/SKILL.md").exists());

    change(
        home,
        SkillsChange::Add {
            name: "create-score".into(),
        },
    )
    .unwrap();
    let builtin = home.join("skills/create-score/SKILL.md");
    let original = fs::read_to_string(&builtin).unwrap().replace(
        "description:",
        "metadata:\n  author: someone\nlicense: MIT\ndescription:",
    );
    fs::write(&builtin, original).unwrap();
    let result = change(
        home,
        SkillsChange::UpdateManaged {
            name: "create-score".into(),
            title: Some("我的创建技能".into()),
            description: "说明".into(),
            body: "内容".into(),
        },
    )
    .unwrap();
    let updated = &result.builtin[0];
    assert_eq!(updated.title.as_deref(), Some("我的创建技能"));
    assert!(updated.content.contains("author: someone"));
    assert!(updated.content.contains("license: MIT"));
}

#[test]
fn builtins_and_custom_skills_survive_reloads() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let added = change(
        home,
        SkillsChange::Add {
            name: "create-score".into(),
        },
    )
    .unwrap();
    assert_eq!(added.added, ["create-score"]);
    assert!(home.join("skills/create-score/SKILL.md").is_file());
    change(
        home,
        SkillsChange::Create {
            content: CUSTOM.into(),
        },
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(home.join("skills/my-skill/SKILL.md")).unwrap(),
        CUSTOM
    );
    change(
        home,
        SkillsChange::SetEnabled {
            name: "my-skill".into(),
            enabled: false,
        },
    )
    .unwrap();
    assert!(!home.join("skills/my-skill").exists());
    assert!(!state(home).unwrap().custom[0].enabled);
    change(
        home,
        SkillsChange::SetEnabled {
            name: "my-skill".into(),
            enabled: true,
        },
    )
    .unwrap();
    assert!(state(home).unwrap().custom[0].enabled);
    change(
        home,
        SkillsChange::Delete {
            name: "my-skill".into(),
        },
    )
    .unwrap();
    change(
        home,
        SkillsChange::Remove {
            name: "create-score".into(),
        },
    )
    .unwrap();
    assert!(state(home).unwrap().custom.is_empty());
    assert!(state(home).unwrap().added.is_empty());
}

#[test]
fn conflicts_and_invalid_content_preserve_existing_data() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    fs::create_dir(home.join("skills")).unwrap();
    fs::create_dir(home.join("skills/my-skill")).unwrap();
    fs::write(home.join("skills/my-skill/other"), "keep").unwrap();
    assert!(change(
        home,
        SkillsChange::Create {
            content: CUSTOM.into()
        }
    )
    .is_err());
    assert!(change(
        home,
        SkillsChange::Delete {
            name: "my-skill".into()
        }
    )
    .is_err());
    assert_eq!(
        fs::read_to_string(home.join("skills/my-skill/other")).unwrap(),
        "keep"
    );
    for name in ["../outside", "-bad", "bad--name", "con", "UPPER"] {
        assert!(change(
            home,
            SkillsChange::Create {
                content: CUSTOM.replace("my-skill", name)
            }
        )
        .is_err());
    }
    assert!(change(
        home,
        SkillsChange::Create {
            content: "---\nname: x\ndescription: test\n---\n".into()
        }
    )
    .is_err());
    assert!(change(
        home,
        SkillsChange::Create {
            content: CUSTOM.replace("my-skill", "create-score")
        }
    )
    .is_err());
}

#[cfg(unix)]
#[test]
fn symlinks_are_never_followed() {
    use std::os::unix::fs::symlink;
    let home = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), home.path().join("skills")).unwrap();
    assert!(state(home.path()).is_err());
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
}

#[test]
fn every_builtin_has_valid_matching_metadata() {
    let groups = skill_groups().unwrap();
    let indexed: std::collections::HashSet<_> = groups
        .iter()
        .flat_map(|group| group.skills.iter().map(|skill| skill.id.as_str()))
        .collect();
    assert_eq!(
        groups
            .iter()
            .map(|group| group.skills.len())
            .collect::<Vec<_>>(),
        [5, 2, 4, 7, 5, 4, 6, 6]
    );
    for dir in BUILTIN_SKILLS.dirs() {
        let name = dir.path().file_name().unwrap().to_str().unwrap();
        assert!(indexed.contains(name) || name == "practice-plan");
        let content = BUILTIN_SKILLS
            .get_file(format!("{name}/SKILL.md"))
            .unwrap()
            .contents_utf8()
            .unwrap();
        assert_eq!(parse(content).unwrap().name, name);
        assert!(BUILTIN_SKILLS
            .get_file(format!("{name}/SKILL.zh-CN.md"))
            .and_then(|file| file.contents_utf8())
            .is_some_and(|body| !body.trim().is_empty()));
        assert!(Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("resources/skills/{name}/assets/result.webp"))
            .is_file());
    }
    assert_eq!(indexed.len() + 1, BUILTIN_SKILLS.dirs().count());
    let examples: Vec<_> = groups.iter().flat_map(|group| &group.skills).collect();
    assert!(examples.iter().all(|skill| !skill.turns.is_empty()));
    for skill in &examples {
        let prompt = &skill.turns[0].prompt;
        for text in [&prompt.zh_cn, &prompt.en_us] {
            assert!(
                !text.trim_start().starts_with("/ossia"),
                "{}: the demo adds the /ossia prefix",
                skill.id
            );
        }
    }
    for id in [
        "read-passage",
        "analyze-phrasing",
        "analyze-key",
        "analyze-key-transpose",
        "simplify-score",
        "arrange-guitar",
        "arrange-instrument-piano-duet",
        "arrange-jianpu",
        "transpose-instrument-part",
        "change-clef",
        "extend-passage",
        "export-musicxml",
    ] {
        assert!(
            examples
                .iter()
                .find(|skill| skill.id == id)
                .unwrap()
                .initial_score
                .is_some(),
            "{id}"
        );
    }
    let guitar = examples
        .iter()
        .find(|skill| skill.id == "arrange-guitar")
        .unwrap();
    assert!(guitar.turns[0].reply.zh_cn.contains("第一把位"));
    let pdf = examples
        .iter()
        .find(|skill| skill.id == "export-pdf")
        .unwrap();
    let serialized = serde_json::to_value(pdf).unwrap();
    assert_eq!(serialized["turns"].as_array().unwrap().len(), 1);
    assert_eq!(
        serialized["turns"][0]["files"][0],
        "Mozart K. 525 第一乐章 中提琴.pdf"
    );
    assert_eq!(
        serialized["turns"][0]["filePreviews"][0]["pages"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    for id in ["export-musicxml", "export-midi", "export-png", "export-svg"] {
        let example = examples.iter().find(|skill| skill.id == id).unwrap();
        assert_eq!(example.turns.len(), 1, "{id}");
        assert!(!example.turns[0].files.is_empty(), "{id}");
    }
    let photos = examples
        .iter()
        .find(|skill| skill.id == "import-image")
        .unwrap();
    assert_eq!(
        photos.turns[0].prompt_image.as_deref(),
        Some("import-image/assets/photo.webp")
    );
    assert_eq!(photos.turns.len(), 2);
    assert!(photos.turns[1..]
        .iter()
        .all(|turn| turn.prompt_image.is_none()));
    assert!(photos.turns.iter().all(|turn| turn.image.is_none()));
    let jianpu = examples
        .iter()
        .find(|skill| skill.id == "jianpu-to-staff")
        .unwrap();
    assert_eq!(
        jianpu.initial_score.as_deref(),
        Some("arrange-jianpu/assets/result.webp")
    );
}

#[test]
fn concurrent_adds_do_not_overwrite_each_other() {
    let home = tempfile::tempdir().unwrap();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let path = home.path().to_owned();
            std::thread::spawn(move || {
                change(
                    &path,
                    SkillsChange::Add {
                        name: "create-score".into(),
                    },
                )
            })
        })
        .collect();
    let successes = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(successes, 1);
    assert_eq!(state(home.path()).unwrap().added, ["create-score"]);
}

#[test]
fn interrupted_deletions_are_cleaned_without_touching_unmanaged_folders() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("skills");
    fs::create_dir(&root).unwrap();
    let pending = root.join(".ossia-deleting-pending");
    fs::create_dir(&pending).unwrap();
    fs::write(pending.join(MARKER), "deleting").unwrap();
    fs::write(pending.join("skill"), "remaining data").unwrap();
    let unrelated = root.join(".ossia-deleting-user");
    fs::create_dir(&unrelated).unwrap();
    state(home.path()).unwrap();
    assert!(!pending.exists());
    assert!(unrelated.exists());
}

#[test]
fn publishing_never_replaces_an_existing_empty_directory() {
    let home = tempfile::tempdir().unwrap();
    let source = home.path().join("source");
    let destination = home.path().join("destination");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&destination).unwrap();
    fs::write(source.join("source-data"), "keep").unwrap();
    assert!(rename_unoccupied(&source, &destination).is_err());
    assert!(source.join("source-data").exists());
    assert_eq!(fs::read_dir(destination).unwrap().count(), 0);
}

#[test]
fn editing_custom_skill_preserves_state_and_other_files() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    change(
        home,
        SkillsChange::Create {
            content: CUSTOM.into(),
        },
    )
    .unwrap();
    fs::write(home.join("skills/my-skill/reference.txt"), "keep").unwrap();
    change(
        home,
        SkillsChange::SetEnabled {
            name: "my-skill".into(),
            enabled: false,
        },
    )
    .unwrap();
    let updated = CUSTOM
        .replace("my-skill", "renamed-skill")
        .replace("Helps with scores.", "New description.");
    let result = change(
        home,
        SkillsChange::Update {
            name: "my-skill".into(),
            content: updated.clone(),
        },
    )
    .unwrap();
    assert_eq!(result.custom[0].name, "renamed-skill");
    assert!(!result.custom[0].enabled);
    assert_eq!(result.custom[0].content, updated);
    assert_eq!(
        fs::read_to_string(home.join("skills-disabled/renamed-skill/reference.txt")).unwrap(),
        "keep"
    );
    assert!(change(
        home,
        SkillsChange::Update {
            name: "renamed-skill".into(),
            content: CUSTOM.replace("my-skill", "create-score")
        }
    )
    .is_err());
    assert_eq!(state(home).unwrap().custom[0].content, updated);
}

#[test]
fn builtin_can_be_edited_disabled_reenabled_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    change(
        home,
        SkillsChange::Add {
            name: "create-score".into(),
        },
    )
    .unwrap();
    let content = state(home).unwrap().builtin[0]
        .content
        .replace("Read the relevant Ossia", "Edited. Read the relevant Ossia");
    change(
        home,
        SkillsChange::SetEnabled {
            name: "create-score".into(),
            enabled: false,
        },
    )
    .unwrap();
    let edited = change(
        home,
        SkillsChange::Update {
            name: "create-score".into(),
            content: content.clone(),
        },
    )
    .unwrap();
    assert_eq!(edited.added, ["create-score"]);
    assert!(!edited.builtin[0].enabled);
    assert_eq!(state(home).unwrap().builtin[0].content, content);
    assert!(change(
        home,
        SkillsChange::Update {
            name: "create-score".into(),
            content: content.replace("name: create-score", "name: changed")
        }
    )
    .is_err());
    change(
        home,
        SkillsChange::SetEnabled {
            name: "create-score".into(),
            enabled: true,
        },
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(home.join("skills/create-score/SKILL.md")).unwrap(),
        content
    );
    change(
        home,
        SkillsChange::SetEnabled {
            name: "create-score".into(),
            enabled: false,
        },
    )
    .unwrap();
    change(
        home,
        SkillsChange::Remove {
            name: "create-score".into(),
        },
    )
    .unwrap();
    assert!(state(home).unwrap().added.is_empty());
}
