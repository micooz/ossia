use super::*;

#[test]
fn published_element_ids_survive_reflow_only_with_matching_source_and_target() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../website/public/scores");
    let mut checked = 0;
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_dir() {
            continue;
        }
        let bytes = fs::read(path.join("geometry.json")).unwrap();
        let before = Anchors::read(&path, &ContentHash::of(&bytes)).unwrap();
        let Some(id) = before.elements.iter().next() else {
            continue;
        };
        let target = SelectionTarget::Element {
            element_id: id.clone(),
        };
        let mut moved = Anchors::default();
        let changed = HashSet::new();
        assert!(!before.matches(&moved, &target, true, &changed));
        moved.elements.insert(id.clone());
        assert!(before.matches(&moved, &target, true, &changed));
        assert!(!before.matches(&moved, &target, false, &changed));
        checked += 1;
    }
    assert!(checked > 1);
}
