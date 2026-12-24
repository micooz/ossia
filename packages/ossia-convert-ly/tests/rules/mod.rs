use super::*;

#[test]
fn exercise_each_version_step_in_order() {
    let mut steps = RULES.iter().copied().flatten();
    let mut previous = [2, 14, 0];
    for line in include_str!("../fixtures/rules.txt").lines() {
        let (version, body) = line.split_once(' ').unwrap_or((line, "{ c'4 }"));
        let &([major, minor, patch], apply) = steps.next().unwrap();
        assert_eq!(format!("{major}.{minor}.{patch}"), version);
        assert!([major, minor, patch] > previous);
        previous = [major, minor, patch];
        let source = format!("\n{body}\n");
        let mut m = Step {
            source: Cow::Borrowed(&source),
            warnings: vec![],
        };
        apply(&mut m).unwrap();
        assert_eq!(
            m.source != source || !m.warnings.is_empty(),
            line.contains(' '),
            "{line}"
        );
    }
    assert!(steps.next().is_none());
    let [major, minor, patch] = previous;
    assert_eq!(format!("{major}.{minor}.{patch}"), TARGET);
}
