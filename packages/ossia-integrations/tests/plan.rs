use super::*;
use std::fs;

#[test]
fn plugin_activation_failure_restores_replaced_and_new_files() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ["existing", "new"].map(|name| dir.path().join(name));
    fs::write(&paths[0], "old").unwrap();
    let files = paths.clone().map(|path| FilePlan {
        path,
        bytes: b"new".to_vec(),
        kind: "plugin",
    });
    let preview = PluginPlan::inspect(files.to_vec(), None, false);
    assert_eq!(preview.conflicts.len(), 1);
    assert_eq!(preview.checked().unwrap_err().code, ErrorCode::Conflict);
    let files = PluginPlan::inspect(files.to_vec(), None, true)
        .checked()
        .unwrap();
    let plan = PluginPlan::prepare(files).unwrap();
    assert_eq!(fs::read(&paths[0]).unwrap(), b"old");
    assert!(!paths[1].exists());
    let result = plan.activate(|| {
        for path in &paths {
            assert_eq!(fs::read(path).unwrap(), b"new");
        }
        Err(record::storage("activation failed"))
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&paths[0]).unwrap(), b"old");
    assert!(!paths[1].exists());
}
