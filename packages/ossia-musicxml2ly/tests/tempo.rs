use super::*;

impl MetronomeMark {
    pub(crate) fn parentheses(&self) -> bool {
        self.parentheses.0
    }
    pub(crate) fn placement(&self) -> Option<Placement> {
        self.placement.0
    }
    pub(crate) fn quarter_bpm(&self) -> Option<FloatType> {
        self.number
            .map(|number| convert_tempo_by_referent(number, self.referent.quarter_length(), 1.0))
    }
    pub(crate) fn sounding_quarter_bpm(&self) -> Option<FloatType> {
        match self.number_sounding {
            Some(number) => Some(convert_tempo_by_referent(
                number,
                self.referent.quarter_length(),
                1.0,
            )),
            None => self.quarter_bpm(),
        }
    }
}

impl MetricModulation {
    pub(crate) fn old_referent(&self) -> Option<&Duration> {
        self.old.as_ref().map(MetronomeMark::referent)
    }
    pub(crate) fn new_referent(&self) -> Option<&Duration> {
        self.new.as_ref().map(MetronomeMark::referent)
    }
    pub(crate) fn number(&self) -> Option<FloatType> {
        self.new.as_ref().and_then(MetronomeMark::number)
    }
}

#[test]
fn modulation_converts_the_old_pulse_then_carries_its_count_to_the_new_pulse() {
    let mut previous = MetronomeMark::default();
    previous.set_number(Some(90.0));
    let mut modulation = MetricModulation::new();
    modulation.set_old_referent(Duration::new(1.5).unwrap(), Some(&previous));
    modulation.set_new_referent(Duration::quarter());
    assert_eq!(modulation.old.as_ref().unwrap().quarter_bpm(), Some(90.0));
    assert_eq!(modulation.number(), Some(60.0));
    assert_eq!(modulation.new.as_ref().unwrap().quarter_bpm(), Some(60.0));
}
