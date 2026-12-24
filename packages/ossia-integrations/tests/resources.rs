use super::*;
use crate::{HostPaths, Integrator};
use ossia_types::DEFAULT_BACKEND_PORT;
use std::collections::BTreeMap;

#[test]
fn bundled_resources_are_complete() {
    let resources = ResourceSource::Bundled;
    let skill = resources.read_text(Resource::SKILL).unwrap();
    assert!(skill.starts_with("---\nname: ossia\n"));
    assert!(resources.read(Resource::ICON).unwrap().starts_with(b"<svg"));
    for resource in [
        Resource::SKILL_PIANO,
        Resource::SKILL_SINGLE_STAFF,
        Resource::SKILL_GUITAR_TAB,
        Resource::SKILL_CHINESE_ENSEMBLE,
    ] {
        assert!(resources
            .read_text(resource)
            .unwrap()
            .starts_with("\\version \"2.26.0\"\n"));
    }
    let guitar_tab = resources.read_text(Resource::SKILL_GUITAR_TAB).unwrap();
    assert!(guitar_tab.contains("\\new TabStaff"));
    assert!(!guitar_tab.contains("\\new StaffGroup"));
    assert!(guitar_tab.contains("\\set Staff.midiInstrument"));
    assert!(guitar_tab.contains("\\key c \\major"));
    assert!(guitar_tab.contains("c4\\5 d4\\5 e4\\4 f4\\4"));
    assert!(guitar_tab.contains("markup-system-spacing"));
    let piano = resources.read_text(Resource::SKILL_PIANO).unwrap();
    assert!(piano.contains("\\key c \\major"));
    assert!(piano.contains("c4 d e f"));
    assert!(resources
        .read_text(Resource::SKILL_JIANPU)
        .unwrap()
        .starts_with("% ossia:notation=jianpu\n\\version \"2.26.0\"\n"));
    for resource in [
        Resource::SKILL_PIANO,
        Resource::SKILL_SINGLE_STAFF,
        Resource::SKILL_GUITAR_TAB,
        Resource::SKILL_CHINESE_ENSEMBLE,
    ] {
        assert!(resources
            .read_text(resource)
            .unwrap()
            .contains("tagline = ##f"));
    }
    let chinese = resources
        .read_text(Resource::SKILL_CHINESE_ENSEMBLE)
        .unwrap();
    assert!(chinese.contains("instrumentName = \"二胡\""));
    assert!(chinese.contains("instrumentName = \"古筝\""));
    assert!(chinese.contains("tagline = ##f"));
    assert!(!resources
        .read_text(Resource::SKILL_SINGLE_STAFF)
        .unwrap()
        .contains("set-paper-size"));
}

#[test]
fn directory_resources_report_missing_files() {
    let root = tempfile::tempdir().unwrap();
    let resources = ResourceSource::directory(root.path()).unwrap();
    assert!(resources.read(Resource::SKILL).is_err());
}

#[test]
fn default_integrator_reads_embedded_resources() {
    let root = tempfile::tempdir().unwrap();
    let integrator = Integrator::with_paths(
        root.path().join("library"),
        std::env::current_exe().unwrap(),
        HostPaths {
            codex_home: root.path().join("codex"),
            dsh_home: root.path().join("dsh"),
            workbuddy_home: root.path().join("home"),
            workbuddy_apps: Vec::new(),
            claude_bin: None,
            codex_bin: None,
            dsh_bin: None,
            launch_env: BTreeMap::new(),
        },
        DEFAULT_BACKEND_PORT,
    )
    .unwrap()
    .with_shared_root(root.path().join("shared"))
    .unwrap();

    let skill = integrator.skill().unwrap();
    assert!(skill.contains("# Ossia"));
    assert!(skill.contains("ossia_guide"));
    assert!(skill.contains("read its `text`"));
    assert!(skill.contains("relevant linked path"));
    assert!(!integrator.icon().unwrap().is_empty());
}
