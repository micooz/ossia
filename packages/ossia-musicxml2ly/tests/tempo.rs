use super::*;

impl MetronomeMark {
    pub(crate) fn parentheses(&self) -> bool {
        self.parentheses.0
    }

    pub(crate) fn placement(&self) -> Option<Placement> {
        self.placement.0
    }

    pub(crate) fn number_sounding(&self) -> Option<FloatType> {
        self.number_sounding
    }
}

impl MetricModulation {
    pub(crate) fn units(&self) -> (&Duration, &Duration) {
        (&self.old, &self.next)
    }
}

#[test]
fn tempo_rounding_keeps_fractional_counts_beyond_float_noise() {
    let mut mark = MetronomeMark::default();
    for (given, expected) in [
        (90.0000001, 90.0),
        (89.9999999, 90.0),
        (89.9999, 89.9999),
        (72.5, 72.5),
    ] {
        mark.set_number(given);
        assert_eq!(mark.number(), Some(expected));
    }
}

#[test]
fn playback_tempo_does_not_change_the_printed_count_or_beat_unit() {
    let mut mark = MetronomeMark::default();
    mark.set_referent(Duration::new(1.5).unwrap());
    mark.set_number(60.0);
    let mark = mark.with_number_sounding(96.0);
    assert_eq!(mark.number(), Some(60.0));
    assert_eq!(mark.referent().quarter_length(), 1.5);
    assert_eq!(mark.number_sounding(), Some(96.0));
}
