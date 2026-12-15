use super::{solve_meter_path, MeterEvidence};
#[test]
fn stable_four_pulse_bars_follow_strong_pulses() {
    let times: Vec<_> = (0..21).map(|i| i as f64 * 0.5).collect();
    let n = times.len();
    let strength: Vec<_> = (0..n)
        .map(|i| if i % 4 == 0 { 2.0 } else { -1.0 })
        .collect();
    let zero = vec![0.0; n];
    let local = vec![0.5; n];
    let cadence = vec![[0.0; 6]; n];
    let allowed = vec![false; n];
    let arrivals = vec![0; n];
    let evidence = MeterEvidence {
        times: &times,
        strength: &strength,
        subdivision: &zero,
        local_interval: &local,
        first: 0,
        last: 20,
        templates: &[2],
        first_anchor: Some(0),
        allow_changes: false,
        switch_cost: 5.0,
        cadence: &cadence,
        boundary: &zero,
        allowed: &allowed,
        required: &allowed,
        extra_pulse: &vec![false; n],
        arrivals: &arrivals,
    };
    let (bars, _) = solve_meter_path(&evidence).unwrap();
    assert_eq!(
        bars.iter().map(|b| b.pulse).collect::<Vec<_>>(),
        [0, 4, 8, 12, 16, 20]
    );
    assert!(bars.iter().all(|b| b.template == 2));
}

#[test]
fn required_change_switches_to_the_requested_pulse_count() {
    let times: Vec<_> = (0..=21).map(|i| i as f64 * 0.5).collect();
    let n = times.len();
    let strength: Vec<_> = (0..n)
        .map(|i| {
            if [0, 2, 4, 6, 8, 10, 12, 15, 18, 21].contains(&i) {
                3.0
            } else {
                -2.0
            }
        })
        .collect();
    let zero = vec![0.0; n];
    let local = vec![0.5; n];
    let cadence = vec![[0.0; 6]; n];
    let mut required = vec![false; n];
    required[12] = true;
    let mut arrivals = vec![0; n];
    arrivals[12] = 3;
    let evidence = MeterEvidence {
        times: &times,
        strength: &strength,
        subdivision: &zero,
        local_interval: &local,
        first: 0,
        last: 21,
        templates: &[0, 1],
        first_anchor: Some(0),
        allow_changes: true,
        switch_cost: 5.0,
        cadence: &cadence,
        boundary: &zero,
        allowed: &required,
        required: &required,
        extra_pulse: &vec![false; n],
        arrivals: &arrivals,
    };
    let (bars, _) = solve_meter_path(&evidence).unwrap();
    assert!(bars.iter().any(|bar| bar.pulse == 12 && bar.template == 1));
    assert!(bars
        .iter()
        .filter(|bar| bar.pulse < 12)
        .all(|bar| bar.template == 0));
}

#[test]
fn a_local_repair_must_reach_the_existing_right_barline() {
    let n = 40;
    let times: Vec<_> = (0..n).map(|i| i as f64 * 0.5).collect();
    let zeros = vec![0.; n];
    let flags = vec![false; n];
    let mut region = MeterEvidence {
        times: &times,
        first: 10,
        last: 16,
        first_anchor: Some(10),
        templates: &[1],
        strength: &zeros,
        subdivision: &zeros,
        local_interval: &vec![0.5; n],
        allow_changes: false,
        switch_cost: 5.,
        cadence: &vec![[0.; 6]; n],
        boundary: &zeros,
        allowed: &flags,
        required: &flags,
        extra_pulse: &flags,
        arrivals: &vec![0; n],
    };
    let path = super::solve_to_boundary(&region).unwrap().0;
    assert_eq!(
        path.iter().map(|b| b.pulse).collect::<Vec<_>>(),
        [10, 13, 16]
    );
    region.last = 17;
    assert!(super::solve_to_boundary(&region).is_err());
    assert_eq!(
        solve_meter_path(&region).unwrap().0.last().unwrap().pulse,
        16
    );
}
