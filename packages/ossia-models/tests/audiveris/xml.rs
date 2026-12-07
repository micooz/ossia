use super::*;

#[test]
fn rejects_missing_and_multiple_movements() {
    let root = tempfile::tempdir().unwrap();
    assert!(collect(root.path()).unwrap_err().detail.unwrap()["reason"] == "omr-no-output");
    fs::write(root.path().join("a.xml"), "<score-partwise/>").unwrap();
    fs::write(root.path().join("b.xml"), "<score-partwise/>").unwrap();
    let error = collect(root.path()).unwrap_err();
    assert_eq!(error.detail.unwrap()["reason"], "omr-multiple-movements");
}

#[test]
fn validates_one_xml_and_records_its_hash() {
    let root = tempfile::tempdir().unwrap();
    let bytes = b"<?xml version=\"1.0\"?><score-partwise/>";
    fs::write(root.path().join("score.xml"), bytes).unwrap();
    let output = collect(root.path()).unwrap();
    assert_eq!(output.output_hash, ContentHash::of(bytes));
    assert_eq!(fs::read(root.path().join("result.xml")).unwrap(), bytes);
}
