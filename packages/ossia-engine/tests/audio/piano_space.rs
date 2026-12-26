use super::*;

#[test]
fn stereo_response_matches_the_modal_impulse_through_wraparound_and_decays() {
    let mut space = PianoSpace::new();
    for _ in 0..CAPACITY - 7 {
        assert_eq!(space.next(0., 0.), [0., 0.]);
    }
    for n in 0..CAPACITY * 2 {
        let impulse = if n == 0 { 1. } else { 0. };
        let actual = space.next(impulse, impulse);
        let mut expected = [0_f64; 2];
        if n < LENGTH {
            let t = n as f64 / RATE;
            for (frequency, decay, left, right) in [
                (97., 0.021, 0.092, 0.072),
                (173., 0.017, 0.056, 0.082),
                (317., 0.012, 0.066, 0.047),
            ] {
                let body = (TAU * frequency * t).sin() * (-t / decay).exp() * 2. / (decay * RATE);
                expected[0] += left * body;
                expected[1] += right * body;
            }
        }
        for (channel, side) in expected.iter_mut().zip(&space.reflections) {
            for &(delay, level) in side {
                if (delay..=delay + 2).contains(&n) {
                    *channel += f64::from(level) * [0.25, 0.5, 0.25][n - delay];
                }
            }
        }
        for (a, e) in actual.into_iter().zip(expected) {
            assert!((f64::from(a) - e).abs() < 1e-8, "frame {n}: {a} != {e}");
        }
    }
}

#[test]
fn ensemble_reflections_omit_the_piano_body() {
    let mut room = PianoSpace::new();
    let delay = room.reflections[0][0].0;
    assert_eq!(room.next(0., 1.), [0., 0.]);
    for _ in 1..delay {
        assert_eq!(room.next(0., 0.), [0., 0.]);
    }
    assert_eq!(room.next(0., 0.), [0.056 * 0.25, 0.]);
}

#[test]
fn open_string_selects_a_narrow_partial_and_damps_it() {
    let energy = |hz: f64| {
        let mut mode = StringMode::new((440., 0.2));
        let mut sum = 0.;
        for n in 0..11025 {
            let y = mode.next((TAU * hz * n as f64 / RATE).sin() as f32, n);
            if n >= 8820 {
                assert_eq!(y, 0.);
            }
            sum += y * y;
        }
        sum
    };
    let matched = energy(440.);
    assert!(matched > 1. && matched < 7.);
    assert!(energy(523.) < matched * 0.02);
}
