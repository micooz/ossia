use super::*;

#[test]
fn navigation_labels_preserve_the_written_abbreviation() {
    let mut mark = RepeatExpression::new(RepeatExpressionKind::DalSegnoAlFine);
    assert!(mark.is_valid_text("D.S. al fine"));
    mark.set_text("D.S. al fine");
    assert_eq!(mark.text(), "D.S. al fine");
    assert!(!mark.use_symbol());
}
