use super::*;

#[test]
fn bar_styles_keep_the_order_of_heavy_and_light_strokes() {
    for (written, expected) in [
        ("light-heavy", BarlineType::Final),
        ("heavy-light", BarlineType::HeavyLight),
        ("heavy-heavy", BarlineType::HeavyHeavy),
        ("light-light", BarlineType::Double),
        ("tick", BarlineType::Tick),
        ("short", BarlineType::Short),
        ("none", BarlineType::None),
    ] {
        assert_eq!(BarlineType::from_name(written).unwrap(), expected);
    }
    assert!(BarlineType::from_name("heavy-thin").is_err());
}

#[test]
fn endings_preserve_omitted_numbers_and_nonconsecutive_passes() {
    assert_eq!(Ending::numbers_from_text("").unwrap(), [0]);
    assert_eq!(Ending::numbers_from_text("1, 3, 5").unwrap(), [1, 3, 5]);
    assert_eq!(Ending::numbers_from_text("2-4").unwrap(), [2, 3, 4]);
    for invalid in ["1,", "1, 2x", "1-", "first"] {
        assert!(Ending::numbers_from_text(invalid).is_err(), "{invalid}");
    }
}
