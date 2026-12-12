use super::*;

#[test]
fn equal_bar_lengths_have_different_beat_counts() {
    let simple = TimeSignature::new(3, 4).unwrap();
    let compound = TimeSignature::new(6, 8).unwrap();
    assert_eq!(simple.bar_quarter_length(), 3.0);
    assert_eq!(compound.bar_quarter_length(), 3.0);
    assert_eq!(
        (
            simple.beat_sequence.parts().len(),
            compound.beat_sequence.parts().len()
        ),
        (3, 2)
    );
}

#[test]
fn mixed_denominators_preserve_the_displayed_groups_and_bar_length() {
    let meter = TimeSignature::from_ratio_string("2/4+3/8").unwrap();
    assert_eq!(meter.bar_quarter_length(), 3.5);
    assert_eq!(meter.ratio_string(), "2/4+3/8");
}

#[test]
fn bare_numerators_borrow_the_next_denominator_and_keep_written_beam_groups() {
    assert_eq!(
        TimeSignature::parts("3+2+2/8+1/4").unwrap(),
        [(3, 8), (2, 8), (2, 8), (1, 4)]
    );
    assert!(TimeSignature::parts("3/8+2").is_err());
    let summed = TimeSignature::from_ratio_string("3+2/8").unwrap();
    let separate = TimeSignature::from_ratio_string("3/8+2/8").unwrap();
    assert_eq!(summed.ratio_string(), "3/8+2/8");
    assert_eq!(summed.beam_sequence.partition_display(), "3/8+2/8");
    assert_eq!(separate.beam_sequence.partition_display(), "2/8+3/8");
    assert_eq!(summed.bar_quarter_length(), 2.5);
}

#[test]
fn compound_meters_group_eighths_in_threes_unless_marked_slow() {
    for (written, beats) in [("3/8", 1), ("9/8", 3), ("12/8", 4), ("15/8", 5)] {
        let meter = TimeSignature::from_ratio_string(written).unwrap();
        assert_eq!(meter.beat_sequence.parts().len(), beats, "{written}");
        assert!(
            meter
                .beat_sequence
                .parts()
                .iter()
                .all(|beat| beat.quarter_length() == 1.5)
        );
    }
    let slow = TimeSignature::from_ratio_string("slow 6/8").unwrap();
    assert_eq!(slow.beat_sequence.parts().len(), 6);
    assert_eq!(slow.bar_quarter_length(), 3.0);
}

#[test]
fn five_quarters_subdivide_beams_into_two_then_three_quarters() {
    let meter = TimeSignature::new(5, 4).unwrap();
    let [first, second] = meter.beam_sequence.parts() else {
        panic!("expected two beam groups")
    };
    assert_eq!(first.partition_display(), "1/4+1/4");
    assert_eq!(second.partition_display(), "1/4+1/4+1/4");
    let additive = TimeSignature::from_ratio_string("5/8+3/8").unwrap();
    assert_eq!(additive.beat_sequence.parts()[0].parts().len(), 5);
    assert_eq!(additive.beat_sequence.parts()[1].parts().len(), 3);
}

#[test]
fn meter_bounds_reject_invalid_ratios_before_partitioning() {
    for ratio in ["", "0/4", "4/0", "2/4+1/0", "3/x", "10001/8"] {
        assert!(
            matches!(
                TimeSignature::from_ratio_string(ratio),
                Err(Error::Meter(_))
            ),
            "{ratio}"
        );
    }
    assert!(TimeSignature::new(4, 0).is_err());
}

#[test]
fn short_beats_keep_their_written_values_at_the_subdivision_limit() {
    let meter = TimeSignature::new(2, 128).unwrap();
    assert_eq!(meter.beat_sequence.partition_display(), "1/128+1/128");
    assert_eq!(meter.bar_quarter_length(), 1.0 / 16.0);
    assert!(TimeSignature::new(2, 256).is_err());
}

#[test]
fn additive_compound_beats_keep_their_written_lengths() {
    let meter = TimeSignature::from_ratio_string("6/8+3/4").unwrap();
    let [compound, simple] = meter.beat_sequence.parts() else {
        panic!("expected two groups")
    };
    assert_eq!(compound.partition_display(), "3/8+3/8");
    assert_eq!(simple.partition_display(), "1/4+1/4+1/4");
    assert_eq!(meter.ratio_string(), "6/8+3/4");
    assert_eq!(meter.bar_quarter_length(), 6.0);
}

#[test]
fn seven_eighths_prefers_two_two_three_while_written_groups_keep_their_order() {
    let regular = TimeSignature::new(7, 8).unwrap();
    assert_eq!(regular.beam_sequence.partition_display(), "2/8+2/8+3/8");
    let explicit = TimeSignature::from_ratio_string("3+2+2/8").unwrap();
    assert_eq!(explicit.beam_sequence.partition_display(), "3/8+2/8+2/8");
    assert_eq!(
        explicit.beat_sequence.parts()[0].partition_display(),
        "1/8+1/8+1/8"
    );
}

#[test]
fn beat_subdivision_prefers_larger_units_before_equal_numerator_groups() {
    for (ratio, expected) in [
        ("4/4+1/4", "1/2+1/2"),
        ("8/8+1/8", "1/2+1/2"),
        ("4/1+1/1", "2/1+2/1"),
        ("9/8+1/8", "3/8+3/8+3/8"),
        ("1/16+1/8", "1/32+1/32"),
    ] {
        let meter = TimeSignature::from_ratio_string(ratio).unwrap();
        assert_eq!(
            meter.beat_sequence.parts()[0].partition_display(),
            expected,
            "{ratio}"
        );
    }
}

#[test]
fn an_odd_denominator_cannot_be_halved_into_unequal_total_time() {
    let Err(Error::Meter(message)) = TimeSignature::from_ratio_string("4/3+1/3") else {
        panic!("expected a subdivision error")
    };
    assert_eq!(message, "Cannot set partition by ['1/1', '1/1']");
}

#[test]
fn mixed_denominators_reject_an_unrepresentable_common_ratio() {
    for ratio in ["1/65537+5/65539", "102/61+102/67+102/71+102/73+102/79"] {
        let Err(Error::Meter(message)) = TimeSignature::from_ratio_string(ratio) else {
            panic!("expected an overflow error for {ratio}");
        };
        assert_eq!(message, "mixed meter ratio is too large", "{ratio}");
    }
}
