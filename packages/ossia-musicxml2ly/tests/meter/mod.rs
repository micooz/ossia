use super::*;

#[test]
fn equal_bar_lengths_have_different_beat_counts() {
    let simple = TimeSignature::new(3, 4).unwrap();
    let compound = TimeSignature::new(6, 8).unwrap();
    assert_eq!(simple.bar_quarter_length(), 3.0);
    assert_eq!(compound.bar_quarter_length(), 3.0);
    assert_eq!(
        (simple.beat_sequence.len(), compound.beat_sequence.len()),
        (3, 2)
    );
}

#[test]
fn mixed_denominators_preserve_the_displayed_groups_and_bar_length() {
    let meter = TimeSignature::from_ratio_string("2/4+3/8").unwrap();
    assert_eq!(meter.bar_quarter_length(), 3.5);
    assert_eq!(meter.ratio_string(), "2/4+3/8");
}
